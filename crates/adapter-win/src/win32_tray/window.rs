// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Vòng lặp cửa sổ khay (wnd_proc), menu chuột phải và hàm chạy chính run().

unsafe extern "system" fn wnd_proc(
    hwnd: *mut c_void,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    catch_unwind(AssertUnwindSafe(|| {
        wnd_proc_inner(hwnd, msg, w_param, l_param)
    }))
    .unwrap_or(0)
}

unsafe fn wnd_proc_inner(hwnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_TRAYICON => {
            let ev = l_param as usize;
            if ev == WM_LBUTTONUP {
                HOST.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            flip_vietnamese(st);
                        }
                    }
                });
            } else if ev == WM_RBUTTONUP {
                show_context_menu(hwnd);
            }
            0
        }
        WM_COMMAND => {
            let id = w_param & 0xFFFF;
            match id {
                IDM_TOGGLE => HOST.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            flip_vietnamese(st);
                        }
                    }
                }),
                IDM_TOGGLE_ALL => HOST.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            flip_for_all_apps(st);
                        }
                    }
                }),
                IDM_TELEX | IDM_VNI | IDM_VIQR => HOST.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            st.method = match id {
                                IDM_VNI => InputMethod::Vni,
                                IDM_VIQR => InputMethod::Viqr,
                                _ => InputMethod::Telex,
                            };
                            st.current_cfg.method = st.method;
                            st.session.set_config(st.current_cfg.clone());
                            if let Some(path) = win_config_path() {
                                let mut rt = win32_secret::load(&path);
                                rt.engine.method = st.method;
                                let _ = win32_secret::save(&path, &rt);
                            }
                        }
                    }
                }),
                IDM_SETTINGS => {
                    // Open native Win32 Settings window directly inside `EnVi.exe` (< 5ms,
                    // 0 PowerShell/WPF crashes over Remote Desktop, instant hot-reload).
                    settings::open(hwnd);
                }
                IDM_ELEVATE => {
                    if let Ok(exe) = std::env::current_exe() {
                        if let Some(exe_str) = exe.to_str() {
                            let verb = to_wide_null("runas");
                            let file = to_wide_null(exe_str);
                            let dir_w = exe.parent().and_then(|p| p.to_str()).map(to_wide_null);
                            let dir_ptr = dir_w.as_ref().map_or(ptr::null(), |v| v.as_ptr());
                            // SAFETY: All wide strings are NUL-terminated and live across `ShellExecuteW`.
                            let rc = ShellExecuteW(
                                hwnd,
                                verb.as_ptr(),
                                file.as_ptr(),
                                ptr::null(),
                                dir_ptr,
                                SW_SHOWNORMAL,
                            );
                            if rc > 32 {
                                let _ = DestroyWindow(hwnd);
                            }
                        }
                    }
                }
                IDM_SYNC_TRAY => HOST.with(|cell| {
                    if let Ok(guard) = cell.try_borrow() {
                        if let Some(st) = guard.as_ref() {
                            update_tray_tip(st);
                        }
                    }
                }),
                IDM_RELOAD => HOST.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            let loaded = load_windows_config();
                            st.method = loaded.cfg.method;
                            st.toggle_hotkey = loaded.toggle_hotkey;
                            st.fix_autocomplete = loaded.fix_autocomplete;
                            st.macros_in_english = loaded.macros_in_english;
                            st.current_cfg = loaded.cfg.clone();
                            st.bypass_apps = loaded.bypass_apps;
                            st.remote_hosts = loaded.remote_hosts;
                            // Force focus re-evaluation so new bypass / remote-host lists apply
                            // on the very next keystroke in the current window.
                            st.last_fg_hwnd = 0;
                            st.last_fg_bypassed = st
                                .bypass_apps
                                .iter()
                                .any(|b| b.eq_ignore_ascii_case(&st.last_proc_name));
                            st.session.set_config(loaded.cfg);
                            apply_macros(&mut st.session, &loaded.macros);
                            update_tray_tip(st);
                        }
                    }
                }),
                IDM_CLIP_TCVN3 => convert_clipboard_charset(hwnd, 0),
                IDM_CLIP_TO_UNI => convert_clipboard_charset(hwnd, 1),
                IDM_CLIP_VNI => convert_clipboard_charset(hwnd, 2),
                IDM_CLIP_VNI_TO_UNI => convert_clipboard_charset(hwnd, 3),
                IDM_CLIP_STRIP => convert_clipboard_charset(hwnd, 4),
                IDM_CLIP_UPPER => convert_clipboard_charset(hwnd, 5),
                IDM_CLIP_LOWER => convert_clipboard_charset(hwnd, 6),
                IDM_CLIP_TITLE => convert_clipboard_charset(hwnd, 7),
                IDM_CLIP_INVERT => convert_clipboard_charset(hwnd, 8),
                IDM_CLIP_AUTO_UNI => convert_clipboard_charset(hwnd, 9),
                IDM_UPDATE_NOW => start_update_install(false),
                IDM_CHECK_UPDATE => spawn_manual_check(),
                IDM_DIAG => HOST.with(|cell| {
                    if let Ok(guard) = cell.try_borrow() {
                        if let Some(st) = guard.as_ref() {
                            if let Ok(profile) = std::env::var("USERPROFILE") {
                                let out_path = std::path::PathBuf::from(profile)
                                    .join("Desktop")
                                    .join("envi-diagnostics.json");
                                let _ = std::fs::write(
                                    out_path,
                                    st.session.export_diagnostics_json(),
                                );
                            }
                        }
                    }
                }),
                IDM_SAVE_TYPING => {
                    let saved = HOST.with(|cell| {
                        cell.try_borrow_mut()
                            .ok()
                            .and_then(|mut guard| guard.as_mut().map(save_typing_report))
                            .unwrap_or(false)
                    });
                    tell(if saved {
                        tr(
                            "Đã lưu đoạn vừa gõ vào thư mục EV\\loi-go trong AppData",
                            "Last typing saved to EV\\loi-go in AppData",
                        )
                    } else {
                        tr("Chưa có đoạn gõ nào để lưu", "No recent typing to save")
                    });
                }
                IDM_EXIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_POWERBROADCAST => {
            HOST.with(|cell| {
                if let Ok(mut guard) = cell.try_borrow_mut() {
                    if let Some(st) = guard.as_mut() {
                        st.session.reset_word();
                        st.pending_ctrl_shift = false;
                    }
                }
            });
            1
        }
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if w_param != 0 {
                let _ = DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        other => {
            let open_msg = OPEN_SETTINGS_MSG.load(Ordering::Relaxed);
            if open_msg != 0 && other == open_msg {
                settings::open(hwnd);
                return 0;
            }
            let tb_msg = TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
            if tb_msg != 0 && other == tb_msg {
                HOST.with(|cell| {
                    if let Ok(guard) = cell.try_borrow() {
                        if let Some(st) = guard.as_ref() {
                            let mut nid = NOTIFYICONDATAW {
                                cb_size: size_of::<NOTIFYICONDATAW>() as u32,
                                h_wnd: st.hwnd,
                                u_id: 1,
                                u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                                u_callback_message: WM_TRAYICON,
                                h_icon: if st.vietnamese_enabled {
                                    st.hicon_v
                                } else {
                                    st.hicon_e
                                },
                                sz_tip: [0; 128],
                            };
                            fill_tip(
                                &mut nid.sz_tip,
                                &tray_tip_text(st.vietnamese_enabled, st.toggle_hotkey),
                            );
                            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
                        }
                    }
                });
                return 0;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
    }
}

unsafe fn show_context_menu(hwnd: *mut c_void) {
    let (enabled, method, hk) = HOST.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|guard| {
                guard
                    .as_ref()
                    .map(|s| (s.vietnamese_enabled, s.method, s.toggle_hotkey))
            })
            .unwrap_or((true, InputMethod::Telex, ToggleHotkey::CtrlShift))
    });
    let appearance = win_config_path()
        .map(|p| win32_secret::load(&p).appearance)
        .unwrap_or_default();

    settings::quick_menu::show(settings::quick_menu::QuickMenuModel {
        tray_hwnd: hwnd,
        enabled,
        method,
        hotkey_label: hk.label().to_string(),
        update_tag: pending_update_tag(),
        update_busy: UPDATE_BUSY.load(Ordering::Relaxed) != 0,
        is_admin: settings::is_admin(),
        appearance,
        cmd_toggle: IDM_TOGGLE,
        cmd_telex: IDM_TELEX,
        cmd_vni: IDM_VNI,
        cmd_viqr: IDM_VIQR,
        cmd_update: IDM_UPDATE_NOW,
        cmd_tcvn3_uni: IDM_CLIP_TO_UNI,
        cmd_vni_uni: IDM_CLIP_VNI_TO_UNI,
        cmd_strip: IDM_CLIP_STRIP,
        cmd_upper: IDM_CLIP_UPPER,
        cmd_lower: IDM_CLIP_LOWER,
        cmd_title: IDM_CLIP_TITLE,
        cmd_elevate: IDM_ELEVATE,
        cmd_settings: IDM_SETTINGS,
        cmd_exit: IDM_EXIT,
    });
}

pub fn run() {
    SYNTHETIC_TAG.store(generate_synthetic_nonce() as usize, Ordering::Relaxed);
    // SAFETY: All Win32 handles are checked for null and released before exit.
    unsafe {
        let _ = FreeConsole();
        enable_dpi_awareness();
        let mutex_name = to_wide_null("Local\\VnKey_IME_SINGLE_INSTANCE");
        let mutex = CreateMutexW(ptr::null(), 0, mutex_name.as_ptr());
        let already_running = GetLastError() == ERROR_ALREADY_EXISTS;
        let open_name = to_wide_null("EnViOpenSettings");
        let open_msg = RegisterWindowMessageW(open_name.as_ptr());
        OPEN_SETTINGS_MSG.store(open_msg, Ordering::Relaxed);
        // NULL = bản quyền cao đang giữ mutex (bị từ chối truy cập): cũng là đang chạy.
        if mutex.is_null() || already_running {
            let class_name = to_wide_null("EVTrayWindowClass");
            let existing = FindWindowW(class_name.as_ptr(), ptr::null());
            if !existing.is_null() {
                let _ = PostMessageW(existing, open_msg, 0, 0);
            }
            if !mutex.is_null() {
                let _ = CloseHandle(mutex);
            }
            return;
        }
        INSTANCE_MUTEX.store(mutex as usize, Ordering::Release);
        if let Some(path) = win_config_path() {
            win32_secret::seal_old_file(&path);
            // Tự đồng bộ khởi động cùng Windows (cả bản chạy thẳng không cần cài lẫn bản đã cài).
            let want_startup = win32_secret::load(&path).launch_at_login;
            crate::win32_startup::set_in_background(want_startup);
        }
        let tb_name = to_wide_null("TaskbarCreated");
        TASKBAR_CREATED_MSG.store(RegisterWindowMessageW(tb_name.as_ptr()), Ordering::Relaxed);
        let h_inst = GetModuleHandleW(ptr::null());
        let class_name = to_wide_null("EVTrayWindowClass");
        let wc = WNDCLASSW {
            style: 0,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: ptr::null_mut(),
            h_cursor: ptr::null_mut(),
            hbr_background: ptr::null_mut(),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
        };
        let _ = RegisterClassW(&wc);

        let title = to_wide_null("EnVi");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            h_inst,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        // Chạy quyền cao thì UIPI chặn thông điệp từ quyền thấp; 1 = MSGFLT_ALLOW.
        for allowed in [TASKBAR_CREATED_MSG.load(Ordering::Relaxed), open_msg] {
            ChangeWindowMessageFilterEx(hwnd, allowed, 1, ptr::null_mut());
        }

        // Biểu tượng ứng dụng (ID 1) đã nhúng thẳng vào PE resource của EnVi.exe (0 tệp .ico rời).
        let mut fallback_icon = LoadIconW(h_inst, 1usize as *const u16);
        if fallback_icon.is_null() {
            fallback_icon = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
        }
        let raw_v = create_letter_tray_icon(true);
        let raw_e = create_letter_tray_icon(false);
        let hicon_v = if raw_v.is_null() {
            fallback_icon
        } else {
            raw_v
        };
        let hicon_e = if raw_e.is_null() {
            fallback_icon
        } else {
            raw_e
        };

        let loaded = load_windows_config();
        let mut nid = NOTIFYICONDATAW {
            cb_size: size_of::<NOTIFYICONDATAW>() as u32,
            h_wnd: hwnd,
            u_id: 1,
            u_flags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            u_callback_message: WM_TRAYICON,
            h_icon: hicon_v,
            sz_tip: [0; 128],
        };
        fill_tip(&mut nid.sz_tip, &tray_tip_text(true, loaded.toggle_hotkey));
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        crate::win32_startup::promote_tray_icon_in_background();

        let init_method = loaded.cfg.method;
        let mut init_session = WinSession::new(loaded.cfg.clone());
        apply_macros(&mut init_session, &loaded.macros);
        HOST.with(|cell| {
            *cell.borrow_mut() = Some(HostState {
                session: init_session,
                current_cfg: loaded.cfg,
                vietnamese_enabled: true,
                method: init_method,
                toggle_hotkey: loaded.toggle_hotkey,
                fix_autocomplete: loaded.fix_autocomplete,
                macros_in_english: loaded.macros_in_english,
                hwnd,
                hicon_v,
                hicon_e,
                last_fg_hwnd: 0,
                last_proc_name: String::new(),
                default_enabled: true,
                last_fg_is_browser: false,
                last_fg_title: String::new(),
                last_title_check_ms: 0,
                last_fg_remote: false,
                title_is_listed_host: false,
                title_hints_remote: false,
                last_page_check_ms: 0,
                remote_hosts: loaded.remote_hosts,
                last_fg_bypassed: false,
                bypass_apps: loaded.bypass_apps,
                last_key_time: 0,
                key_is_down: [false; 256],
                held_key: core_ime::HeldKey::default(),
                pending_ctrl_shift: false,
                per_app_enabled: BTreeMap::new(),
            });
        });
        // Nâng ưu tiên tiến trình và luồng hook bàn phím lên mức thời gian thực để khi máy CPU 100%
        // Windows vẫn ưu tiên xử lý phím <0,1 ms (không làm lag bàn phím toàn máy).
        let _ = SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);

        // Background update check (20s after launch, then every 6h) -> tray balloon, 1-click install
        TRAY_HWND_G.store(hwnd as usize, Ordering::Relaxed);
        crate::win32_focus::start();
        spawn_keep_warm();
        spawn_update_checker();
        spawn_rival_watch();

        install_hooks();
        // Watchdog 1 giây (rút từ 3 giây) để nối lại hook ngay nếu Windows gỡ lúc máy quá tải.
        SetTimer(ptr::null_mut(), 0, 1_000, Some(hook_watchdog));
        // EVENT_SYSTEM_FOREGROUND = 3; cờ 2 = bỏ qua cửa sổ của chính mình.
        let fg_hook = SetWinEventHook(3, 3, ptr::null_mut(), on_foreground_changed, 0, 0, 2);

        // EVENT_OBJECT_FOCUS = 0x8005: con trỏ sang ô khác trong cùng cửa sổ.
        let focus_hook =
            SetWinEventHook(0x8005, 0x8005, ptr::null_mut(), on_focus_changed, 0, 0, 2);

        let mut msg = MSG {
            hwnd: ptr::null_mut(),
            message: 0,
            w_param: 0,
            l_param: 0,
            time: 0,
            pt: POINT { x: 0, y: 0 },
        };
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            // Tab, mũi tên, Enter, Esc, Ctrl + 1…5 trong cửa sổ Cài đặt.
            if settings::handle_message((&mut msg as *mut MSG).cast()) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }

        for slot in [&KB_HOOK, &MOUSE_HOOK] {
            let hook = slot.swap(0, Ordering::Relaxed);
            if hook != 0 {
                let _ = UnhookWindowsHookEx(hook as *mut c_void);
            }
        }
        for hook in [fg_hook, focus_hook] {
            if !hook.is_null() {
                let _ = UnhookWinEvent(hook);
            }
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        if !raw_v.is_null() {
            let _ = DestroyIcon(raw_v);
        }
        if !raw_e.is_null() {
            let _ = DestroyIcon(raw_e);
        }
        release_instance_lock();
    }
}

/// Nhả mutex "chỉ một bản chạy"; gọi nhiều lần vẫn chỉ đóng một lần.
fn release_instance_lock() {
    let mutex = INSTANCE_MUTEX.swap(0, Ordering::AcqRel) as *mut c_void;
    if !mutex.is_null() {
        // SAFETY: tay cầm do CreateMutexW trả về, `swap` bảo đảm chỉ đóng một lần.
        unsafe {
            let _ = CloseHandle(mutex);
        }
    }
}
