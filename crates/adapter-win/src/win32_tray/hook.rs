// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Bộ bắt phím WH_KEYBOARD_LL, chuột WH_MOUSE_LL, watchdog tự hồi phục và tắt bộ gõ xung đột.

unsafe extern "system" fn ll_keyboard_proc(code: i32, w_param: usize, l_param: isize) -> isize {
    hook_heartbeat();
    if code < 0 || l_param == 0 {
        return CallNextHookEx(ptr::null_mut(), code, w_param, l_param);
    }
    // Track physical key releases so real fast double-taps (`ee`, `dd`, `aa`, `oo`, `uu`)
    // are NEVER confused with held-key auto-repeat (games WASD / held Backspace).
    if w_param == WM_KEYUP || w_param == WM_SYSKEYUP {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let kb = unsafe { &*(l_param as *const KBDLLHOOKSTRUCT) };
            if kb.dw_extra_info != synthetic_tag() && (kb.vk_code as usize) < 256 {
                let is_cs_up = is_ctrl_or_shift_vk(kb.vk_code);
                HOST.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            st.key_is_down[kb.vk_code as usize] = false;
                            if is_cs_up
                                && st.pending_ctrl_shift
                                && st.toggle_hotkey == ToggleHotkey::CtrlShift
                            {
                                st.pending_ctrl_shift = false;
                                adopt_foreground_app(st);
                                if !yields_to_remote(st) {
                                    flip_vietnamese(st);
                                }
                            }
                        }
                    }
                });
            }
        }));
        return CallNextHookEx(ptr::null_mut(), code, w_param, l_param);
    }
    if w_param != WM_KEYDOWN && w_param != WM_SYSKEYDOWN {
        return CallNextHookEx(ptr::null_mut(), code, w_param, l_param);
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: When `code >= 0`, `l_param` points to a valid `KBDLLHOOKSTRUCT`.
        let kb = unsafe { &*(l_param as *const KBDLLHOOKSTRUCT) };
        if kb.dw_extra_info == synthetic_tag() {
            return false;
        }
        let shift = unsafe { GetAsyncKeyState(VK_SHIFT) } < 0;
        let ctrl = unsafe { GetAsyncKeyState(VK_CONTROL) } < 0;
        let alt = unsafe { GetAsyncKeyState(VK_MENU) } < 0;

        // Track pure Ctrl+Shift tap-to-toggle (cancels if any non-modifier key is pressed).
        if is_ctrl_or_shift_vk(kb.vk_code) {
            let ctrl_eff = ctrl || matches!(kb.vk_code, VK_LCONTROL | VK_RCONTROL | 0x11);
            let shift_eff = shift || matches!(kb.vk_code, VK_LSHIFT | VK_RSHIFT | 0x10);
            HOST.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        if st.toggle_hotkey == ToggleHotkey::CtrlShift
                            && ctrl_eff
                            && shift_eff
                            && !alt
                        {
                            st.pending_ctrl_shift = true;
                        }
                    }
                }
            });
            return false;
        }
        HOST.with(|cell| {
            if let Ok(mut guard) = cell.try_borrow_mut() {
                if let Some(st) = guard.as_mut() {
                    st.pending_ctrl_shift = false;
                }
            }
        });

        // Instant Panic Reset: Ctrl + Alt + Esc clears any stuck composing buffer
        if ctrl && alt && !shift && kb.vk_code as u16 == VK_ESCAPE {
            HOST.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        st.session.reset_word();
                        st.last_title_check_ms = 0;
                    }
                }
            });
            return true;
        }

        // Ctrl + Alt + L: lưu đoạn vừa gõ. Chừa Alt phải vì AltGr + L là chữ "ł" của bàn phím Ba Lan.
        if ctrl
            && alt
            && !shift
            && kb.vk_code as u16 == VK_L
            && unsafe { GetAsyncKeyState(VK_RMENU) } >= 0
        {
            let tray_hwnd = TRAY_HWND_G.load(Ordering::Acquire) as *mut c_void;
            // SAFETY: tray_hwnd do chính app tạo; PostMessageW chịu được HWND đã hủy.
            unsafe {
                let _ = PostMessageW(tray_hwnd, WM_COMMAND, IDM_SAVE_TYPING, 0);
            }
            return true;
        }

        // Familiar global utility shortcuts (dispatched asynchronously via PostMessageW
        // so the WH_KEYBOARD_LL hook returns in <0.05ms):
        // - Ctrl + Shift + F5: Open Settings window
        // - Ctrl + Shift + F6: Quick-convert Clipboard (TCVN3/VNI/NFD -> Unicode NFC)
        // - Ctrl + Shift + F9: Quick-strip Vietnamese diacritics in Clipboard
        if ctrl && shift && !alt {
            let util_cmd = match kb.vk_code as u16 {
                VK_F5 => Some(IDM_SETTINGS),
                VK_F6 => Some(IDM_CLIP_AUTO_UNI),
                VK_F9 => Some(IDM_CLIP_STRIP),
                _ => None,
            };
            if let Some(cmd) = util_cmd {
                let tray_hwnd = TRAY_HWND_G.load(Ordering::Acquire) as *mut c_void;
                if !tray_hwnd.is_null() {
                    unsafe {
                        let _ = PostMessageW(tray_hwnd, WM_COMMAND, cmd, 0);
                    }
                }
                return true;
            }
        }

        // Customizable global toggle hotkey (`envi_runtime::ToggleHotkey`) with per-app memory
        let vk_ascii = match kb.vk_code as u16 {
            VK_Z => b'z',
            VK_E => b'e',
            _ => 0,
        };
        let mut toggle_hit = false;
        if vk_ascii != 0 {
            HOST.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        if st.toggle_hotkey.matches_key(ctrl, alt, shift, vk_ascii)
                            && !yields_to_remote(st)
                        {
                            toggle_hit = true;
                            // Giữ lì phím tắt: chỉ đổi một lần cho mỗi lần nhấn.
                            let slot =
                                &mut st.key_is_down[usize::from(vk_ascii.to_ascii_uppercase())];
                            if !std::mem::replace(slot, true) {
                                adopt_foreground_app(st);
                                flip_vietnamese(st);
                            }
                        }
                    }
                }
            });
        }
        if toggle_hit {
            return true;
        }

        // Reset composing word cleanly on any Ctrl+* shortcut (Ctrl+V/Z/A/X/Backspace)
        // so pasting or undoing never leaves stale characters in the buffer.
        if ctrl && !alt {
            crate::win32_focus::clear_caret_text();
            HOST.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        st.pending_ctrl_shift = false;
                        st.session.reset_word();
                        st.last_title_check_ms = 0;
                    }
                }
            });
            return false;
        }

        // Dedicated Numpad digits (`VK_NUMPAD0..=VK_NUMPAD9`, 0x60..=0x69) must always pass
        // through as raw numbers so Excel/calculator input never turns into VNI tone marks.
        if (0x60..=0x69).contains(&kb.vk_code) {
            crate::win32_focus::clear_caret_text();
            HOST.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        st.session.reset_word();
                        st.last_title_check_ms = 0;
                    }
                }
            });
            return false;
        }

        // Navigation keys (arrows, Home/End/PgUp/PgDn/Delete) break word context cleanly
        let vk16 = kb.vk_code as u16;
        if matches!(
            vk16,
            VK_LEFT
                | VK_UP
                | VK_RIGHT
                | VK_DOWN
                | VK_HOME
                | VK_END
                | VK_PRIOR
                | VK_NEXT
                | VK_DELETE
        ) {
            crate::win32_focus::clear_caret_text();
            crate::win32_focus::check_again();
            HOST.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        st.session.reset_word();
                        st.last_title_check_ms = 0;
                    }
                }
            });
            return false;
        }

        let fg = unsafe { GetForegroundWindow() };
        let fg_id = fg as usize as u64;

        HOST.with(|cell| {
            let Ok(mut guard) = cell.try_borrow_mut() else {
                return false;
            };
            let Some(st) = guard.as_mut() else {
                return false;
            };
            let hwnd_changed = fg_id != st.last_fg_hwnd;
            if hwnd_changed {
                st.last_fg_hwnd = fg_id;
                let proc_name = foreground_process_name(fg);
                if !proc_name.is_empty() {
                    let enabled = envi_runtime::vietnamese_for_app(
                        st.per_app_enabled.get(&proc_name).copied(),
                        st.default_enabled,
                    );
                    if st.vietnamese_enabled != enabled {
                        st.vietnamese_enabled = enabled;
                        post_tray_sync(st.hwnd);
                    }
                }
                st.last_fg_is_browser = is_browser_process(&proc_name);
                crate::win32_focus::watch_page(st.last_fg_is_browser);
                st.last_fg_bypassed = st
                    .bypass_apps
                    .iter()
                    .any(|b| b.eq_ignore_ascii_case(&proc_name));
                st.last_proc_name = proc_name;
                st.last_fg_title.clear();
            }

            // Re-check browser window title (throttled to 200ms during continuous typing).
            // IMPORTANT: On the same browser HWND, NEVER reset the composing word just because
            // a dynamic web page changed its `<title>` (e.g. Messenger `(1)`, ChatGPT, Gmail).
            // Only call `on_focus_changed` when `hwnd_changed` OR `is_remote_tab` actually flipped!
            let title_due = hwnd_changed
                || (st.last_fg_is_browser
                    && kb.time.wrapping_sub(st.last_title_check_ms) >= 200);
            if title_due {
                st.last_title_check_ms = kb.time;
                let cur_title = if st.last_fg_is_browser {
                    foreground_window_title(fg)
                } else {
                    String::new()
                };
                if hwnd_changed || (!cur_title.is_empty() && cur_title != st.last_fg_title) {
                    // Trang vừa đổi có thể tự đặt con trỏ vào ô mật khẩu.
                    crate::win32_focus::check_again();
                    let title = cur_title.trim();
                    st.title_is_listed_host =
                        title_matches_remote_host(title, &st.remote_hosts);
                    st.title_hints_remote = envi_runtime::title_is_remote_session(title);
                    st.last_fg_title = cur_title;
                }
            }
            if st.last_fg_is_browser && kb.time.wrapping_sub(st.last_page_check_ms) >= 2_000 {
                // Trang có thể thành phiên từ xa mà không đổi tên tab.
                st.last_page_check_ms = kb.time;
                crate::win32_focus::check_again();
            }
            let is_remote_tab = st.last_fg_is_browser
                && (st.title_is_listed_host
                    || crate::win32_focus::page_is_remote(fg as usize).unwrap_or(
                        st.title_hints_remote || (!hwnd_changed && st.last_fg_remote),
                    ));
            if hwnd_changed || is_remote_tab != st.last_fg_remote {
                st.last_fg_remote = is_remote_tab;
                let effective_proc = if is_remote_tab {
                    "chrome.remotedesktop.exe".to_owned()
                } else {
                    st.last_proc_name.clone()
                };
                let class_name = foreground_class_name(fg);
                let _ = st.session.on_focus_changed(&WinFocusInfo {
                    hwnd: fg_id,
                    process_name: effective_proc,
                    class_name,
                    tsf_available: false,
                });
            }
            // Ultra-fast early exit (<5us): skip `GetKeyState` + `ToUnicodeEx` completely when
            // Vietnamese is OFF, app is bypassed, or we are yielding to a remote desktop tab!
            let macros_only = !st.vietnamese_enabled && st.macros_in_english;
            if (!st.vietnamese_enabled && !macros_only) || st.last_fg_bypassed {
                return false;
            }
            if st.current_cfg.macros_only != macros_only {
                st.current_cfg.macros_only = macros_only;
                st.session.set_config(st.current_cfg.clone());
            }
            if matches!(kb.vk_code as u16, VK_TAB | VK_RETURN) || hwnd_changed {
                crate::win32_focus::check_again();
            }
            if crate::win32_focus::is_password() {
                st.session.clear_typing_log();
                st.session.reset_word();
                return false;
            }
            if st.last_fg_remote
                && st.current_cfg.remote_policy
                    == ime_protocol::RemoteCommitPolicy::PassThroughToRemote
            {
                return false;
            }

            let mut key_state = [0u8; 256];
            let mut uni_buf = [0u16; 4];
            let caps_on = (unsafe { GetKeyState(VK_CAPITAL) } & 1) != 0;
            let uni_char = if kb.vk_code == VK_PACKET {
                char::from_u32(kb.scan_code)
            } else {
                let (from_to_uni, is_dead_key) = unsafe {
                    if shift {
                        key_state[VK_SHIFT as usize] |= 0x80;
                    }
                    if ctrl {
                        key_state[VK_CONTROL as usize] |= 0x80;
                    }
                    if alt {
                        key_state[VK_MENU as usize] |= 0x80;
                    }
                    if caps_on {
                        key_state[VK_CAPITAL as usize] |= 0x01;
                    }
                    let n = ToUnicodeEx(
                        kb.vk_code,
                        kb.scan_code,
                        key_state.as_ptr(),
                        uni_buf.as_mut_ptr(),
                        4,
                        0x0000_0004,
                        // Win+Space đổi layout mà không đổi cửa sổ: phải hỏi lại mỗi phím.
                        GetKeyboardLayout(GetWindowThreadProcessId(fg, ptr::null_mut())),
                    );
                    if n == 1 {
                        (char::from_u32(u32::from(uni_buf[0])), false)
                    } else {
                        (None, n < 0)
                    }
                };
                if is_dead_key {
                    None
                } else {
                    from_to_uni.or_else(|| {
                        if ctrl || alt {
                            None
                        } else if (0x41..=0x5A).contains(&kb.vk_code) {
                            let base = (kb.vk_code as u8) as char;
                            Some(if shift ^ caps_on {
                                base
                            } else {
                                base.to_ascii_lowercase()
                            })
                        } else if (0x30..=0x39).contains(&kb.vk_code) && !shift {
                            Some((kb.vk_code as u8) as char)
                        } else {
                            None
                        }
                    })
                }
            };

            // Phím giữ lì = KEYDOWN mới khi chưa thấy KEYUP. Không đoán theo thời gian:
            // Windows chờ tới ~1s mới lặp lần đầu, còn gõ đúp nhanh thì có KEYUP ở giữa.
            let vk = kb.vk_code as usize;
            let is_held_repeat = kb.vk_code != VK_PACKET
                && vk < 256
                && std::mem::replace(&mut st.key_is_down[vk], true);
            st.last_key_time = kb.time;
            let press = st
                .held_key
                .press(kb.vk_code, u64::from(kb.time), is_held_repeat);
            if press == core_ime::KeyPress::Slip
                && st.vietnamese_enabled
                && !st.last_fg_remote
                && !ctrl
                && !alt
                && uni_char.is_some_and(char::is_alphanumeric)
            {
                return true;
            }
            // Giữ Backspace: mỗi nhịp xóa đúng một ký tự, bộ lõi vẫn theo được.
            if is_held_repeat && kb.vk_code != u32::from(VK_BACK) {
                st.session.reset_word();
                return false;
            }

            // AltGr = Ctrl + Alt phải: nếu ra chữ ngoài ASCII thì đang gõ chữ, không phải phím tắt.
            let altgr_text = ctrl
                && alt
                && unsafe { GetAsyncKeyState(VK_RMENU) } < 0
                && uni_char.is_some_and(|c| !c.is_ascii() && !c.is_control());
            let (ctrl, alt) = (ctrl && !altgr_text, alt && !altgr_text);

            let ev = WinKeyEvent {
                scan_code: kb.scan_code as u16,
                virtual_key: kb.vk_code as u16,
                unicode_char: uni_char,
                modifiers: KeyModifiers {
                    shift,
                    ctrl,
                    alt,
                    // Win+W, Win+E... là phím tắt hệ thống, không được biến thành chữ.
                    meta: unsafe {
                        GetAsyncKeyState(VK_LWIN) < 0 || GetAsyncKeyState(VK_RWIN) < 0
                    },
                },
                timestamp_ms: u64::from(kb.time),
                rtt_ms: 2,
                is_synthetic: false,
            };

            // Nếu luồng UIA nền vừa đọc được đoạn chữ ngay trước con trỏ (sau click chuột/chuyển ô)
            // và không phải ô mật khẩu/phiên từ xa, nạp vào bộ lõi để sửa dấu ngay giữa từ cũ.
            if !crate::win32_focus::is_password() && !st.last_fg_remote {
                if let Some(before) = crate::win32_focus::take_caret_text(fg as usize) {
                    st.session.recall_text_before_caret(&before);
                }
            }
            let directive = st.session.handle_key(&ev);
            match directive {
                WinDirective::PassThrough
                | WinDirective::UipiElevatedPassThrough { .. }
                | WinDirective::ResetWord { .. }
                | WinDirective::YieldToApp { .. }
                | WinDirective::ClipboardPaste(_)
                | WinDirective::TsfUpdateComposition { .. } => false,
                WinDirective::HandledNoOp => true,
                WinDirective::LegacySendInput {
                    backspaces, text, ..
                } => {
                    // Tự nhận thanh địa chỉ (`CONTROL_EDIT` ngoài `CONTROL_DOCUMENT`) qua UIA;
                    // tuyệt đối không bật xóa gợi ý trong trang web (Google Docs / Notion).
                    let addr_bar = crate::win32_focus::is_address_bar(fg as usize);
                    let fix_ac = st.last_fg_is_browser
                        && !st.last_fg_remote
                        && backspaces > 0
                        && (addr_bar == Some(true)
                            || (st.fix_autocomplete && addr_bar != Some(false)));
                    match send_backspaces_and_unicode(fg, backspaces, &text, fix_ac) {
                        Ok(()) => {
                            // Enter / Tab không nằm trong chữ chèn lại: gửi lại sau chữ.
                            if kb.vk_code == u32::from(VK_RETURN)
                                || kb.vk_code == u32::from(VK_TAB)
                            {
                                send_key_tap(kb.vk_code as u16);
                            }
                            true
                        }
                        // Focus đổi / UIPI: bỏ bộ đệm; chưa chèn gì thì để phím thật đi tiếp.
                        Err(sent) => {
                            st.session.reset_word();
                            envi_runtime::swallow_original_key(sent)
                        }
                    }
                }
                WinDirective::SafeCommitUnicode { text, .. }
                | WinDirective::TsfCommitComposition { text, .. } => {
                    match send_backspaces_and_unicode(fg, 0, &text, false) {
                        Ok(()) => {
                            if kb.vk_code == u32::from(VK_RETURN)
                                || kb.vk_code == u32::from(VK_TAB)
                            {
                                send_key_tap(kb.vk_code as u16);
                            }
                            true
                        }
                        Err(sent) => {
                            st.session.reset_word();
                            envi_runtime::swallow_original_key(sent)
                        }
                    }
                }
            }
        })
    }));

    if matches!(res, Ok(true)) {
        1
    } else {
        CallNextHookEx(ptr::null_mut(), code, w_param, l_param)
    }
}

/// Bấm phím tắt ngay sau khi đổi app (chưa gõ chữ nào): lấy trạng thái của app đang đứng trước
/// rồi mới đảo, nếu không sẽ ghi nhầm sang app cũ.
fn adopt_foreground_app(st: &mut HostState) {
    // SAFETY: GetForegroundWindow không nhận con trỏ; HWND rỗng được xử lý ở hàm đọc tên.
    let proc_name = foreground_process_name(unsafe { GetForegroundWindow() });
    crate::win32_focus::watch_page(is_browser_process(&proc_name));
    if !proc_name.is_empty() && proc_name != st.last_proc_name {
        st.vietnamese_enabled = envi_runtime::vietnamese_for_app(
            st.per_app_enabled.get(&proc_name).copied(),
            st.default_enabled,
        );
        st.last_proc_name = proc_name;
    }
}

/// Công tắc trong Cài đặt: đổi cho mọi app. Không lưu lại, để mở máy lên luôn gõ được tiếng Việt.
fn flip_for_all_apps(st: &mut HostState) {
    st.default_enabled = !st.default_enabled;
    st.per_app_enabled.clear();
    st.vietnamese_enabled = st.default_enabled;
    st.session.reset_word();
    settings::show_enabled(st.default_enabled);
    sound_the_switch(st.default_enabled);
    update_tray_tip(st);
}

fn sound_the_switch(vietnamese: bool) {
    if TOGGLE_SOUND.load(Ordering::Relaxed) {
        crate::win32_sound::play(vietnamese);
    }
}

/// Ghi đoạn vừa gõ ra tệp trên máy, chỉ khi người dùng chủ động bấm. Không gửi đi đâu.
fn save_typing_report(st: &mut HostState) -> bool {
    let report = st.session.take_typing_report();
    let Some(dir) = win_config_path().and_then(|p| Some(p.parent()?.join("loi-go"))) else {
        return false;
    };
    if report.is_empty() || std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let body = format!(
        "EnVi {} | {} | method={:?} smartRestore={} autoCorrect={}\n{report}",
        env!("CARGO_PKG_VERSION"),
        st.last_proc_name,
        st.method,
        st.current_cfg.smart_restore,
        st.current_cfg.auto_correct,
    );
    std::fs::write(dir.join(format!("loi-{seconds}.txt")), body).is_ok()
}

/// Đang điều khiển máy khác: phím chuyển là của máy kia, đổi cả hai bên thì lệch nhau.
fn yields_to_remote(st: &HostState) -> bool {
    st.current_cfg.remote_policy == ime_protocol::RemoteCommitPolicy::PassThroughToRemote
        && (st.last_fg_remote || crate::is_remote_win_process(&st.last_proc_name))
}

/// Đổi Việt/Anh cho app đang gõ (chỉ đẩy tin nhắn cập nhật khay bất đồng bộ để không chặn hook).
fn flip_vietnamese(st: &mut HostState) {
    st.vietnamese_enabled = !st.vietnamese_enabled;
    st.session.reset_word();
    if !st.last_proc_name.is_empty() {
        st.per_app_enabled
            .insert(st.last_proc_name.clone(), st.vietnamese_enabled);
    }
    sound_the_switch(st.vietnamese_enabled);
    post_tray_sync(st.hwnd);
}

#[repr(C)]
struct PROCESSENTRY32W {
    size: u32,
    usage: u32,
    pid: u32,
    heap_id: usize,
    module_id: u32,
    threads: u32,
    parent_pid: u32,
    priority: i32,
    flags: u32,
    exe: [u16; 260],
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
    fn Process32FirstW(snapshot: *mut c_void, entry: *mut PROCESSENTRY32W) -> i32;
    fn Process32NextW(snapshot: *mut c_void, entry: *mut PROCESSENTRY32W) -> i32;
    fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn TerminateProcess(process: *mut c_void, exit_code: u32) -> i32;
}

/// Tắt các bộ gõ khác trong phiên đăng nhập này, trả về tên những app đã tắt.
fn quit_rivals() -> Vec<String> {
    const TH32CS_SNAPPROCESS: u32 = 2;
    const PROCESS_TERMINATE: u32 = 1;
    let mut quit = Vec::new();
    // SAFETY: cấu trúc ra đúng kích thước, mọi handle được kiểm rồi đóng trong hàm này.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot.is_null() || snapshot as isize == -1 {
            return quit;
        }
        let mut own_session = 0;
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut own_session);
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.size = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let len = entry.exe.iter().position(|&c| c == 0).unwrap_or(260);
            let name = String::from_utf16_lossy(&entry.exe[..len]);
            let mut session = 0;
            // Quyền quản trị thấy cả app của người dùng khác trên máy: không đụng.
            if envi_runtime::is_rival_ime_exe(&name)
                && ProcessIdToSessionId(entry.pid, &mut session) != 0
                && session == own_session
            {
                let process = OpenProcess(PROCESS_TERMINATE, 0, entry.pid);
                if !process.is_null() {
                    if TerminateProcess(process, 0) != 0 {
                        quit.push(name);
                    }
                    let _ = CloseHandle(process);
                }
            }
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        let _ = CloseHandle(snapshot);
    }
    quit
}

fn spawn_rival_watch() {
    const WINDOW: std::time::Duration = std::time::Duration::from_secs(600);
    let _ = std::thread::Builder::new()
        .name("envi-rival-watch".to_owned())
        .spawn(|| {
            let mut recent: Vec<std::time::Instant> = Vec::new();
            loop {
                recent.retain(|at| at.elapsed() < WINDOW);
                // Bộ gõ kia tự mở lại thì thôi sau 3 lần, không giằng co cả ngày.
                if QUIT_RIVALS.load(Ordering::Relaxed) && recent.len() < 3 {
                    let quit = quit_rivals();
                    if !quit.is_empty() {
                        recent.push(std::time::Instant::now());
                        let names = quit.join(", ");
                        notify(&if english() {
                            format!("Quit {names} so letters are not doubled.")
                        } else {
                            format!("Đã tắt {names} để không gõ chồng.")
                        });
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(10));
            }
        });
}

static KB_HOOK: AtomicUsize = AtomicUsize::new(0);
static MOUSE_HOOK: AtomicUsize = AtomicUsize::new(0);
static LAST_HOOK_TICK: AtomicU32 = AtomicU32::new(0);

fn hook_heartbeat() {
    // SAFETY: GetTickCount không nhận tham số.
    LAST_HOOK_TICK.store(unsafe { GetTickCount() }, Ordering::Relaxed);
}

/// Gỡ (nếu có) rồi cài lại hai hook; phải chạy trên luồng bơm thông điệp.
fn install_hooks() {
    let pairs: [(
        &AtomicUsize,
        i32,
        unsafe extern "system" fn(i32, usize, isize) -> isize,
    ); 2] = [
        (&KB_HOOK, WH_KEYBOARD_LL, ll_keyboard_proc),
        (&MOUSE_HOOK, WH_MOUSE_LL, ll_mouse_proc),
    ];
    for (slot, id, callback) in pairs {
        // SAFETY: handle trong slot do chính hàm này tạo; callback sống suốt chương trình.
        unsafe {
            let old = slot.swap(0, Ordering::Relaxed);
            if old != 0 {
                let _ = UnhookWindowsHookEx(old as *mut c_void);
            }
            let new = SetWindowsHookExW(id, callback, ptr::null_mut(), 0);
            slot.store(new as usize, Ordering::Relaxed);
        }
    }
    // Phím gõ lúc hook chết không được ghi lại: từ đang nhớ và phím đang giữ đều có thể sai.
    HOST.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(st) = guard.as_mut() {
                st.session.reset_word();
                st.key_is_down = [false; 256];
            }
        }
    });
    hook_heartbeat();
}

unsafe extern "system" fn hook_watchdog(_: *mut c_void, _: u32, _: usize, _: u32) {
    let mut info = LASTINPUTINFO {
        cb_size: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dw_time: 0,
    };
    // SAFETY: info là con trỏ ra hợp lệ, cb_size đúng kích thước.
    if unsafe { GetLastInputInfo(&mut info) } != 0
        && envi_runtime::hook_looks_dead(info.dw_time, LAST_HOOK_TICK.load(Ordering::Relaxed))
    {
        let _ = catch_unwind(AssertUnwindSafe(install_hooks));
    }
}

/// Đổi cửa sổ (kể cả bằng chuột) thì nạp trạng thái của app đó, để bật/tắt từ khay ghi đúng app.
unsafe extern "system" fn on_foreground_changed(
    _: *mut c_void,
    _: u32,
    hwnd: *mut c_void,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // Thanh tác vụ / vùng khay không phải app người dùng đang gõ.
        let class = foreground_class_name(hwnd);
        if matches!(
            class.as_str(),
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
        ) {
            return;
        }
        HOST.with(|cell| {
            if let Ok(mut guard) = cell.try_borrow_mut() {
                if let Some(st) = guard.as_mut() {
                    crate::win32_focus::check_again();
                    let before = st.vietnamese_enabled;
                    // Win+L, UAC: KEYUP rơi vào màn hình bảo mật, không để phím bị coi là đang giữ.
                    st.key_is_down = [false; 256];
                    adopt_foreground_app(st);
                    if st.vietnamese_enabled != before {
                        update_tray_tip(st);
                    }
                }
            }
        });
    }));
}

unsafe extern "system" fn on_focus_changed(
    _: *mut c_void,
    _: u32,
    _: *mut c_void,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    crate::win32_focus::check_again();
}

unsafe extern "system" fn ll_mouse_proc(code: i32, w_param: usize, l_param: isize) -> isize {
    hook_heartbeat();
    if code >= 0 && (w_param == WM_LBUTTONDOWN || w_param == WM_RBUTTONDOWN) {
        crate::win32_focus::check_again();
        let _ = catch_unwind(AssertUnwindSafe(|| {
            HOST.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        st.pending_ctrl_shift = false;
                        st.session.reset_word();
                        st.last_title_check_ms = 0;
                    }
                }
            });
        }));
    }
    CallNextHookEx(ptr::null_mut(), code, w_param, l_param)
}

