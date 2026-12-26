// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Khởi tạo DPI, biểu tượng khay V/E, đọc cửa sổ đứng trước và gửi phím Unicode.

fn apply_macros(session: &mut WinSession, macros: &BTreeMap<String, String>) {
    let dict = session.engine_mut().dictionary_mut();
    dict.clear();
    for (k, v) in macros {
        let _ = dict.insert(k.clone(), v.clone());
    }
}

fn foreground_class_name(hwnd: *mut c_void) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    // SAFETY: `hwnd` is non-null and `buf` is a valid writable UTF-16 buffer.
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    }
}

fn tray_tip_text(enabled: bool, hk: ToggleHotkey) -> String {
    let mode = if enabled {
        tr("Tiếng Việt [V]", "Vietnamese [V]")
    } else {
        tr("Tiếng Anh [E]", "English [E]")
    };
    format!("EnVi: {mode} ({} {})", hk.label(), tr("đổi", "to switch"))
}

/// Declare System-DPI awareness so the Settings window and tray menu render crisp at
/// 125–200% scaling. Resolved dynamically so `EnVi.exe` still starts on older Windows.
unsafe fn enable_dpi_awareness() {
    // Use already-loaded `user32.dll` handle (avoids DLL search path & HMODULE refcount leak).
    let user32 = to_wide_null("user32.dll");
    let h = GetModuleHandleW(user32.as_ptr());
    if !h.is_null() {
        let p = GetProcAddress(h, b"SetProcessDpiAwarenessContext\0".as_ptr());
        if !p.is_null() {
            let f = std::mem::transmute::<*const c_void, unsafe extern "system" fn(isize) -> i32>(
                p,
            );
            // Ưu tiên PER_MONITOR_AWARE_V2 (-4) để kéo cửa sổ qua màn hình 150%/200% sắc nét,
            // rơi về SYSTEM_AWARE (-2) trên bản Windows cũ không hỗ trợ -4.
            if f(-4) != 0 || f(-2) != 0 {
                return;
            }
        }
    }
    let _ = SetProcessDPIAware();
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill_tip(tip: &mut [u16; 128], text: &str) {
    tip.fill(0);
    for (dst, src) in tip.iter_mut().take(127).zip(text.encode_utf16()) {
        *dst = src;
    }
}

/// Draw a crisp 32x32 32-bit BGRA System Tray icon (Scarlet Red `V` or Apple Blue `E`)
/// using pure Win32 GDI `CreateBitmap` + `CreateIconIndirect` (zero external dependencies).
fn create_letter_tray_icon(is_v: bool) -> *mut c_void {
    const S: usize = 32;
    let mut pixels = [0u32; S * S];
    let (r, g, b): (u32, u32, u32) = if is_v { (235, 56, 51) } else { (32, 126, 245) };
    let fg: u32 = (0xFF << 24) | (r << 16) | (g << 8) | b;

    let mut set_px = |x: i32, y: i32| {
        if x >= 0 && x < S as i32 && y >= 0 && y < S as i32 {
            pixels[(y as usize) * S + (x as usize)] = fg;
        }
    };

    if is_v {
        // Bold geometric `V` (y = 4..28, left stroke x: 4->16, right stroke x: 27->15, thickness 5px)
        for y in 4..=27i32 {
            let t = (y - 4) as f32 / 23.0;
            let lx = (4.0 + t * 11.5) as i32;
            let rx = (27.0 - t * 11.5) as i32;
            for dx in -2..=2i32 {
                set_px(lx + dx, y);
                set_px(rx + dx, y);
            }
        }
    } else {
        // Bold geometric `E` (vertical spine x = 6..11, 3 horizontal bars at top/mid/bottom)
        for y in 4..=27i32 {
            for x in 6..=11i32 {
                set_px(x, y);
            }
        }
        for x in 6..=25i32 {
            for y in 4..=8i32 {
                set_px(x, y);
            }
            for y in 23..=27i32 {
                set_px(x, y);
            }
        }
        for x in 6..=22i32 {
            for y in 13..=17i32 {
                set_px(x, y);
            }
        }
    }

    let mask = [0u8; (S / 8) * S];
    // SAFETY: `pixels` and `mask` are valid stack arrays matching 32x32 32bpp/1bpp dimensions.
    unsafe {
        let hbm_color = CreateBitmap(S as i32, S as i32, 1, 32, pixels.as_ptr().cast());
        let hbm_mask = CreateBitmap(S as i32, S as i32, 1, 1, mask.as_ptr().cast());
        if hbm_color.is_null() || hbm_mask.is_null() {
            if !hbm_color.is_null() {
                let _ = DeleteObject(hbm_color);
            }
            if !hbm_mask.is_null() {
                let _ = DeleteObject(hbm_mask);
            }
            return ptr::null_mut();
        }
        let ii = ICONINFO {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask,
            hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);
        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);
        hicon
    }
}

/// Đẩy yêu cầu cập nhật biểu tượng khay sang luồng cửa sổ qua `PostMessageW` thay vì gọi
/// đồng bộ `Shell_NotifyIconW` (có thể treo 4 giây khi Explorer khựng và khiến Windows cắt hook).
fn post_tray_sync(hwnd: *mut c_void) {
    if !hwnd.is_null() {
        // SAFETY: `hwnd` do chính EnVi tạo; `PostMessageW` không chặn và tự bỏ qua nếu cửa sổ đã hủy.
        unsafe {
            let _ = PostMessageW(hwnd, WM_COMMAND, IDM_SYNC_TRAY, 0);
        }
    }
}

struct TraySyncMsg {
    hwnd: usize,
    hicon: usize,
    tip: [u16; 128],
}

static TRAY_SYNC_TX: std::sync::OnceLock<std::sync::mpsc::SyncSender<TraySyncMsg>> =
    std::sync::OnceLock::new();

/// Hạ ưu tiên luồng nền xuống `BELOW_NORMAL` để không bao giờ tranh CPU với luồng hook bàn phím.
fn lower_background_thread_priority() {
    // SAFETY: `GetCurrentThread` trả về pseudo-handle hợp lệ của luồng hiện tại.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

/// Luồng nền chuyên gọi `Shell_NotifyIconW(NIM_MODIFY)` ngoài luồng hook bàn phím:
/// khi Explorer khựng (có thể treo tới 4 giây), hook `WH_KEYBOARD_LL` vẫn phản hồi <0,1 ms.
fn tray_sync_sender() -> &'static std::sync::mpsc::SyncSender<TraySyncMsg> {
    TRAY_SYNC_TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<TraySyncMsg>(1);
        let _ = std::thread::Builder::new()
            .name("envi-tray-sync".to_owned())
            .spawn(move || {
                lower_background_thread_priority();
                while let Ok(msg) = rx.recv() {
                    let nid = NOTIFYICONDATAW {
                        cb_size: size_of::<NOTIFYICONDATAW>() as u32,
                        h_wnd: msg.hwnd as *mut c_void,
                        u_id: 1,
                        u_flags: NIF_TIP | NIF_ICON,
                        u_callback_message: WM_TRAYICON,
                        h_icon: msg.hicon as *mut c_void,
                        sz_tip: msg.tip,
                    };
                    // SAFETY: `hwnd` và `hicon` sống suốt vòng đời ứng dụng.
                    unsafe {
                        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                    }
                }
            });
        tx
    })
}

/// Giữ ấm các trang mã `core-ime` và bảng từ điển Bloom (250 KB) trong RAM khi máy bận/thiếu RAM,
/// tránh Windows đẩy sang `pagefile.sys` gây khựng phím đầu tiên trong `WH_KEYBOARD_LL`.
fn spawn_keep_warm() {
    let _ = std::thread::Builder::new()
        .name("envi-keep-warm".to_owned())
        .spawn(|| {
            lower_background_thread_priority();
            let mut warm = WinSession::new(LayoutConfig::default());
            let _ = warm.on_focus_changed(&WinFocusInfo {
                hwnd: 1,
                process_name: "warm.exe".to_owned(),
                class_name: "Edit".to_owned(),
                tsf_available: false,
            });
            let seq = ['v', 'i', 'e', 'e', 't', 'j', ' '];
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3));
                for (idx, ch) in seq.iter().copied().enumerate() {
                    let _ = warm.handle_key(&WinKeyEvent {
                        scan_code: 0,
                        virtual_key: if ch == ' ' { 0x20 } else { ch.to_ascii_uppercase() as u16 },
                        unicode_char: Some(ch),
                        modifiers: KeyModifiers::default(),
                        timestamp_ms: idx as u64 + 1,
                        rtt_ms: 1,
                        is_synthetic: false,
                    });
                }
                warm.reset_word();
            }
        });
}

fn update_tray_tip(state: &HostState) {
    let mut tip = [0u16; 128];
    let label = tray_tip_text(state.vietnamese_enabled, state.toggle_hotkey);
    fill_tip(&mut tip, &label);
    let msg = TraySyncMsg {
        hwnd: state.hwnd as usize,
        hicon: if state.vietnamese_enabled {
            state.hicon_v as usize
        } else {
            state.hicon_e as usize
        },
        tip,
    };
    let _ = tray_sync_sender().try_send(msg);
}

fn foreground_window_title(hwnd: *mut c_void) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 256];
    // SAFETY: Với cửa sổ thuộc tiến trình khác, `GetWindowTextW` đọc trực tiếp bộ đệm tiêu đề
    // trong kernel (~1 µs, 0 IPC), KHÔNG gửi `WM_GETTEXT` nên không bao giờ treo khi trình duyệt lag.
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len > 0 {
        let n = (len as usize).min(buf.len() - 1);
        String::from_utf16_lossy(&buf[..n])
    } else {
        String::new()
    }
}

fn is_browser_process(proc_name: &str) -> bool {
    crate::win_os::is_browser_exe(proc_name)
}

fn foreground_process_name(hwnd: *mut c_void) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut pid: u32 = 0;
    // SAFETY: `hwnd` is non-null and `pid` is a valid out-pointer.
    unsafe {
        let _ = GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return String::new();
        }
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if hproc.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut len: u32 = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut len);
        let _ = CloseHandle(hproc);
        if ok != 0 && len > 0 {
            let clamped = (len as usize).min(buf.len());
            let full = String::from_utf16_lossy(&buf[..clamped]);
            return full.rsplit(['\\', '/']).next().unwrap_or("").to_owned();
        }
    }
    String::new()
}

/// Gửi một lần nhấn phím thật (gắn thẻ tổng hợp để hook bỏ qua).
fn send_key_tap(vk: u16) {
    let tag = synthetic_tag();
    let inputs = [0, KEYEVENTF_KEYUP].map(|flags| INPUT {
        r#type: INPUT_KEYBOARD,
        u: INPUT_UNION {
            ki: KEYBDINPUT {
                w_vk: vk,
                w_scan: 0,
                dw_flags: flags,
                time: 0,
                dw_extra_info: tag,
            },
        },
    });
    // SAFETY: inputs là mảng 2 phần tử sống suốt lời gọi, kích thước phần tử đúng INPUT.
    unsafe {
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

fn send_backspaces_and_unicode(
    expected_fg: *mut c_void,
    backspaces: usize,
    text: &str,
    fix_browser_autocomplete: bool,
) -> Result<(), u32> {
    let tag = synthetic_tag();
    // Release whichever physical Shift key (Left/Right) is held around synthetic Backspaces
    // so uppercase typing (`Tiếng`, `Việt`, `ĐƯỢC`) never sends `Shift+Backspace` AND never
    // leaves Shift stuck down if the user releases Shift mid-injection.
    let lshift_held = backspaces > 0 && unsafe { GetAsyncKeyState(VK_LSHIFT as i32) } < 0;
    let rshift_held = backspaces > 0 && unsafe { GetAsyncKeyState(VK_RSHIFT as i32) } < 0;
    let cancel_ac = fix_browser_autocomplete && backspaces > 0;
    // Đếm chính xác số sự kiện INPUT cần gửi: mỗi ký tự `\n` phát 4 sự kiện (Shift+Enter down/up),
    // mỗi UTF-16 code unit khác phát 2 sự kiện, cộng thêm tối đa 6 sự kiện cho Shift/Space/Backspace.
    let newline_count = text.bytes().filter(|&b| b == b'\n').count();
    let need = (backspaces + text.encode_utf16().count()) * 2 + newline_count * 2 + 10;
    let mut stack_buf = [INPUT {
        r#type: INPUT_KEYBOARD,
        u: INPUT_UNION {
            ki: KEYBDINPUT {
                w_vk: 0,
                w_scan: 0,
                dw_flags: 0,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }; 64];
    let mut stack_len = 0usize;
    let mut heap_buf: Vec<INPUT> = if need > 64 {
        Vec::with_capacity(need)
    } else {
        Vec::new()
    };
    let mut use_stack = need <= 64;
    let mut push_in = |inp: INPUT| {
        if use_stack && stack_len < 64 {
            stack_buf[stack_len] = inp;
            stack_len += 1;
        } else {
            // Phòng thủ tuyệt đối: nếu lỡ vượt 64 sự kiện, chuyển toàn bộ phần stack sang heap
            // thay vì cắt cụt (tránh kẹt dính phím VK_SHIFT toàn hệ thống).
            if use_stack {
                heap_buf.reserve(stack_len + 16);
                heap_buf.extend_from_slice(&stack_buf[..stack_len]);
                use_stack = false;
            }
            heap_buf.push(inp);
        }
    };
    for (held, vk) in [
        (lshift_held, VK_LSHIFT as u16),
        (rshift_held, VK_RSHIFT as u16),
    ] {
        if held {
            push_in(INPUT {
                r#type: INPUT_KEYBOARD,
                u: INPUT_UNION {
                    ki: KEYBDINPUT {
                        w_vk: vk,
                        w_scan: 0,
                        dw_flags: KEYEVENTF_KEYUP,
                        time: 0,
                        dw_extra_info: tag,
                    },
                },
            });
        }
    }
    if cancel_ac {
        const VK_SPACE: u16 = 0x20;
        for (vk, flags) in [
            (VK_SPACE, 0),
            (VK_SPACE, KEYEVENTF_KEYUP),
            (VK_BACK, 0),
            (VK_BACK, KEYEVENTF_KEYUP),
        ] {
            push_in(INPUT {
                r#type: INPUT_KEYBOARD,
                u: INPUT_UNION {
                    ki: KEYBDINPUT {
                        w_vk: vk,
                        w_scan: 0,
                        dw_flags: flags,
                        time: 0,
                        dw_extra_info: tag,
                    },
                },
            });
        }
    }
    for _ in 0..backspaces {
        push_in(INPUT {
            r#type: INPUT_KEYBOARD,
            u: INPUT_UNION {
                ki: KEYBDINPUT {
                    w_vk: VK_BACK,
                    w_scan: 0,
                    dw_flags: 0,
                    time: 0,
                    dw_extra_info: tag,
                },
            },
        });
        push_in(INPUT {
            r#type: INPUT_KEYBOARD,
            u: INPUT_UNION {
                ki: KEYBDINPUT {
                    w_vk: VK_BACK,
                    w_scan: 0,
                    dw_flags: KEYEVENTF_KEYUP,
                    time: 0,
                    dw_extra_info: tag,
                },
            },
        });
    }
    // Note: `KEYEVENTF_UNICODE` already carries exact uppercase UTF-16 codepoints, so we
    // intentionally do NOT re-press Shift synthetically (prevents stuck Shift if released).
    for ch in text.chars() {
        if ch == '\n' {
            // Shift+Enter: trong khung chat, Enter trần sẽ gửi đi tin nhắn đang soạn dở.
            for (vk, flags) in [
                (VK_SHIFT as u16, 0),
                (VK_RETURN, 0),
                (VK_RETURN, KEYEVENTF_KEYUP),
                (VK_SHIFT as u16, KEYEVENTF_KEYUP),
            ] {
                push_in(INPUT {
                    r#type: INPUT_KEYBOARD,
                    u: INPUT_UNION {
                        ki: KEYBDINPUT {
                            w_vk: vk,
                            w_scan: 0,
                            dw_flags: flags,
                            time: 0,
                            dw_extra_info: tag,
                        },
                    },
                });
            }
            continue;
        }
        let mut buf = [0u16; 2];
        for unit in ch.encode_utf16(&mut buf).iter().copied() {
            push_in(INPUT {
                r#type: INPUT_KEYBOARD,
                u: INPUT_UNION {
                    ki: KEYBDINPUT {
                        w_vk: 0,
                        w_scan: unit,
                        dw_flags: KEYEVENTF_UNICODE,
                        time: 0,
                        dw_extra_info: tag,
                    },
                },
            });
            push_in(INPUT {
                r#type: INPUT_KEYBOARD,
                u: INPUT_UNION {
                    ki: KEYBDINPUT {
                        w_vk: 0,
                        w_scan: unit,
                        dw_flags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dw_extra_info: tag,
                    },
                },
            });
        }
    }
    // Re-press whichever physical Shift key was temporarily released around Backspaces
    // inside the SAME atomic `SendInput` batch so holding Shift for ALL-CAPS (`VIEETJ`)
    // or `CapsLock + Shift + dd` never drops Shift state on subsequent keys.
    for (held, vk) in [
        (lshift_held, VK_LSHIFT as u16),
        (rshift_held, VK_RSHIFT as u16),
    ] {
        if held && unsafe { GetAsyncKeyState(i32::from(vk)) } < 0 {
            push_in(INPUT {
                r#type: INPUT_KEYBOARD,
                u: INPUT_UNION {
                    ki: KEYBDINPUT {
                        w_vk: vk,
                        w_scan: 0,
                        dw_flags: 0,
                        time: 0,
                        dw_extra_info: tag,
                    },
                },
            });
        }
    }
    let slice: &[INPUT] = if use_stack {
        &stack_buf[..stack_len]
    } else {
        &heap_buf
    };
    if !slice.is_empty() {
        // Cross-window focus guard: if foreground HWND changed before `SendInput`,
        // abort immediately so we NEVER delete characters in the newly focused window.
        if !expected_fg.is_null() && unsafe { GetForegroundWindow() } != expected_fg {
            return Err(0);
        }
        let Ok(expected) = u32::try_from(slice.len()) else {
            return Err(0);
        };
        // SAFETY: `slice` is a valid contiguous slice of `INPUT` structs.
        let sent = unsafe { SendInput(expected, slice.as_ptr(), size_of::<INPUT>() as i32) };
        return if sent == expected { Ok(()) } else { Err(sent) };
    }
    Ok(())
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
            lower_background_thread_priority();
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

