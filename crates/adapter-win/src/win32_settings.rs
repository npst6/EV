// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Native Win32 Settings window built directly inside `VnKey.exe` (zero PowerShell, zero WPF
//! GPU/Remote-Desktop crashes, < 5ms open time, instant hot-reload).

#[cfg(not(target_os = "windows"))]
pub fn open_native_settings(_tray_hwnd: *mut std::ffi::c_void) {}

#[cfg(target_os = "windows")]
#[allow(unsafe_code, clippy::upper_case_acronyms)]
pub fn open_native_settings(tray_hwnd: *mut std::ffi::c_void) {
    win32_ui::open_settings_window(tray_hwnd);
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code, clippy::upper_case_acronyms)]
mod win32_ui {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use ev_runtime::{load_config_with_backup, EvRuntimeConfig, ToggleHotkey};
    use ime_protocol::{InputMethod, RemoteCommitPolicy, TonePlacement};

    const WS_OVERLAPPED: u32 = 0x0000_0000;
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_SYSMENU: u32 = 0x0008_0000;
    const WS_MINIMIZEBOX: u32 = 0x0002_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_CHILD: u32 = 0x4000_0000;
    const WS_TABSTOP: u32 = 0x0001_0000;
    const BS_AUTOCHECKBOX: u32 = 0x0003;
    const BS_DEFPUSHBUTTON: u32 = 0x0001;
    const BS_PUSHBUTTON: u32 = 0x0000;
    const CBS_DROPDOWNLIST: u32 = 0x0003;
    const CBS_HASSTRINGS: u32 = 0x0200;

    const WM_CREATE: u32 = 0x0001;
    const WM_DESTROY: u32 = 0x0002;
    const WM_COMMAND: u32 = 0x0111;
    const WM_SETFONT: u32 = 0x0030;
    const WM_CLOSE: u32 = 0x0010;
    const BM_GETCHECK: u32 = 0x00F0;
    const BM_SETCHECK: u32 = 0x00F1;
    const BST_CHECKED: usize = 1;
    const CB_ADDSTRING: u32 = 0x0143;
    const CB_SETCURSEL: u32 = 0x014E;
    const CB_GETCURSEL: u32 = 0x0147;

    const IDM_RELOAD: usize = 1008;
    const IDC_ENABLED: usize = 2001;
    const IDC_METHOD: usize = 2002;
    const IDC_HOTKEY: usize = 2003;
    const IDC_MODERN: usize = 2004;
    const IDC_SMART: usize = 2005;
    const IDC_AUTOCORR: usize = 2006;
    const IDC_REMOTE: usize = 2007;
    const IDC_SAVE: usize = 2008;
    const IDC_CLOSE: usize = 2009;
    const IDC_STATUS: usize = 2010;

    const COLOR_BTNFACE: isize = 15;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;
    const DEFAULT_CHARSET: u32 = 1;
    const FW_NORMAL: i32 = 400;

    static REGISTERED: AtomicBool = AtomicBool::new(false);
    static SETTINGS_HWND: AtomicUsize = AtomicUsize::new(0);
    static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
    static UI_FONT: AtomicUsize = AtomicUsize::new(0);

    #[repr(C)]
    struct WNDCLASSW {
        style: u32,
        lpfn_wnd_proc: Option<unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize>,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateFontW(
            c_height: i32,
            c_width: i32,
            c_escapement: i32,
            c_orientation: i32,
            c_weight: i32,
            b_italic: u32,
            b_underline: u32,
            b_strike_out: u32,
            i_char_set: u32,
            i_out_precision: u32,
            i_clip_precision: u32,
            i_quality: u32,
            i_pitch_and_family: u32,
            psz_face_name: *const u16,
        ) -> *mut c_void;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(lp_wnd_class: *const WNDCLASSW) -> u16;
        fn CreateWindowExW(
            dw_ex_style: u32,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: u32,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: *mut c_void,
            h_menu: *mut c_void,
            h_instance: *mut c_void,
            lp_param: *mut c_void,
        ) -> *mut c_void;
        fn DefWindowProcW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn SendMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize;
        fn PostMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn GetDlgItem(h_dlg: *mut c_void, n_id_dlg_item: i32) -> *mut c_void;
        fn SetWindowTextW(h_wnd: *mut c_void, lp_string: *const u16) -> i32;
        fn ShowWindow(h_wnd: *mut c_void, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(h_wnd: *mut c_void) -> i32;
        fn DestroyWindow(h_wnd: *mut c_void) -> i32;
        fn IsWindow(h_wnd: *mut c_void) -> i32;
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn LoadCursorW(h_inst: *mut c_void, lp_cursor_name: *const u16) -> *mut c_void;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn config_path() -> Option<std::path::PathBuf> {
        std::env::var("APPDATA")
            .ok()
            .map(|a| std::path::PathBuf::from(a).join("EV").join("config.json"))
    }

    fn save_config_json(cfg: &EvRuntimeConfig) {
        let Some(path) = config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if path.exists() {
            let mut bak = path.as_os_str().to_os_string();
            bak.push(".bak");
            let _ = std::fs::copy(&path, std::path::PathBuf::from(bak));
        }
        let method_i = match cfg.engine.method {
            InputMethod::Vni => 1,
            InputMethod::Viqr => 2,
            _ => 0,
        };
        let tone_i = match cfg.engine.tone_placement {
            TonePlacement::Classic => 0,
            TonePlacement::Modern => 1,
        };
        let remote_i = match cfg.engine.remote_policy {
            RemoteCommitPolicy::LocalSafeCommit => 1,
            RemoteCommitPolicy::PassThroughToRemote => 0,
        };
        let esc = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
        };
        let macros_json: Vec<String> = cfg
            .macros
            .iter()
            .map(|(k, v)| format!("\"{}\":\"{}\"", esc(k), esc(v)))
            .collect();
        let apps_json: Vec<String> = cfg
            .bypass_apps
            .iter()
            .map(|a| format!("\"{}\"", esc(a)))
            .collect();
        let json = format!(
            "{{\n  \"schemaVersion\": 1,\n  \"vietnameseEnabled\": {},\n  \"method\": {},\n  \"modernTone\": {},\n  \"smartRestore\": {},\n  \"autoCorrect\": {},\n  \"macroEnabled\": {},\n  \"autoUpdate\": true,\n  \"remoteMode\": {},\n  \"toggleHotkey\": \"{}\",\n  \"macros\": {{{}}},\n  \"bypassApps\": [{}]\n}}\n",
            cfg.vietnamese_enabled,
            method_i,
            tone_i,
            cfg.engine.smart_restore,
            cfg.engine.auto_correct,
            cfg.macro_enabled,
            remote_i,
            cfg.toggle_hotkey.as_config_str(),
            macros_json.join(","),
            apps_json.join(","),
        );
        let _ = std::fs::write(&path, json.as_bytes());
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn add_ctrl(
        parent: *mut c_void,
        h_inst: *mut c_void,
        font: *mut c_void,
        cls: &str,
        text: &str,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        id: usize,
    ) -> *mut c_void {
        let w_cls = to_wide(cls);
        let w_txt = to_wide(text);
        let hwnd = CreateWindowExW(
            0,
            w_cls.as_ptr(),
            w_txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            x,
            y,
            w,
            h,
            parent,
            id as *mut c_void,
            h_inst,
            ptr::null_mut(),
        );
        if !hwnd.is_null() && !font.is_null() {
            let _ = SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        }
        hwnd
    }

    unsafe extern "system" fn settings_wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        match msg {
            WM_CREATE => {
                let h_inst = GetModuleHandleW(ptr::null());
                let mut font = UI_FONT.load(Ordering::Relaxed) as *mut c_void;
                if font.is_null() {
                    let face = to_wide("Segoe UI");
                    font = CreateFontW(
                        -15,
                        0,
                        0,
                        0,
                        FW_NORMAL,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        0,
                        0,
                        5,
                        0,
                        face.as_ptr(),
                    );
                    UI_FONT.store(font as usize, Ordering::Relaxed);
                }
                let rt = config_path()
                    .map(|p| load_config_with_backup(&p))
                    .unwrap_or_default();

                let chk_en = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "BUTTON",
                    "Bật gõ Tiếng Việt (tự nhớ V/E theo từng ứng dụng)",
                    BS_AUTOCHECKBOX | WS_TABSTOP,
                    20,
                    18,
                    410,
                    24,
                    IDC_ENABLED,
                );
                if rt.vietnamese_enabled {
                    let _ = SendMessageW(chk_en, BM_SETCHECK, BST_CHECKED, 0);
                }

                let _ = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "STATIC",
                    "Kiểu gõ:",
                    0,
                    20,
                    56,
                    130,
                    22,
                    0,
                );
                let cb_m = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "COMBOBOX",
                    "",
                    CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP,
                    160,
                    52,
                    270,
                    120,
                    IDC_METHOD,
                );
                for item in ["Telex (Mặc định)", "VNI", "VIQR"] {
                    let w = to_wide(item);
                    let _ = SendMessageW(cb_m, CB_ADDSTRING, 0, w.as_ptr() as isize);
                }
                let m_idx = match rt.engine.method {
                    InputMethod::Vni => 1,
                    InputMethod::Viqr => 2,
                    _ => 0,
                };
                let _ = SendMessageW(cb_m, CB_SETCURSEL, m_idx, 0);

                let _ = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "STATIC",
                    "Phím tắt V ↔ E:",
                    0,
                    20,
                    92,
                    130,
                    22,
                    0,
                );
                let cb_hk = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "COMBOBOX",
                    "",
                    CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP,
                    160,
                    88,
                    270,
                    150,
                    IDC_HOTKEY,
                );
                for item in [
                    "Alt + Z (Mặc định)",
                    "Ctrl + Shift",
                    "Ctrl + Shift + Z",
                    "Ctrl + Shift + E",
                    "Ctrl + Alt + E",
                ] {
                    let w = to_wide(item);
                    let _ = SendMessageW(cb_hk, CB_ADDSTRING, 0, w.as_ptr() as isize);
                }
                let hk_idx = match rt.toggle_hotkey {
                    ToggleHotkey::CtrlShift => 1,
                    ToggleHotkey::CtrlShiftZ => 2,
                    ToggleHotkey::CtrlShiftE => 3,
                    ToggleHotkey::CtrlAltE => 4,
                    ToggleHotkey::AltZ => 0,
                };
                let _ = SendMessageW(cb_hk, CB_SETCURSEL, hk_idx, 0);

                let chk_mod = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "BUTTON",
                    "Đặt dấu kiểu mới (hoà, khoẻ, thuý)",
                    BS_AUTOCHECKBOX | WS_TABSTOP,
                    20,
                    128,
                    410,
                    24,
                    IDC_MODERN,
                );
                if rt.engine.tone_placement == TonePlacement::Modern {
                    let _ = SendMessageW(chk_mod, BM_SETCHECK, BST_CHECKED, 0);
                }

                let chk_sr = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "BUTTON",
                    "Smart Restore (giữ nguyên 176.634 từ Tiếng Anh & code)",
                    BS_AUTOCHECKBOX | WS_TABSTOP,
                    20,
                    158,
                    410,
                    24,
                    IDC_SMART,
                );
                if rt.engine.smart_restore {
                    let _ = SendMessageW(chk_sr, BM_SETCHECK, BST_CHECKED, 0);
                }

                let chk_ac = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "BUTTON",
                    "Tự động sửa lỗi chính tả (bảo vệ 21.627 âm tiết Việt)",
                    BS_AUTOCHECKBOX | WS_TABSTOP,
                    20,
                    188,
                    410,
                    24,
                    IDC_AUTOCORR,
                );
                if rt.engine.auto_correct {
                    let _ = SendMessageW(chk_ac, BM_SETCHECK, BST_CHECKED, 0);
                }

                let _ = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "STATIC",
                    "Điều khiển từ xa:",
                    0,
                    20,
                    226,
                    130,
                    22,
                    0,
                );
                let cb_rm = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "COMBOBOX",
                    "",
                    CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP,
                    160,
                    222,
                    270,
                    100,
                    IDC_REMOTE,
                );
                for item in ["Tự nhường máy từ xa (Mặc định)", "Gõ trực tiếp từ máy này"]
                {
                    let w = to_wide(item);
                    let _ = SendMessageW(cb_rm, CB_ADDSTRING, 0, w.as_ptr() as isize);
                }
                let rm_idx = match rt.engine.remote_policy {
                    RemoteCommitPolicy::LocalSafeCommit => 1,
                    RemoteCommitPolicy::PassThroughToRemote => 0,
                };
                let _ = SendMessageW(cb_rm, CB_SETCURSEL, rm_idx, 0);

                let ver_text = format!(
                    "VnKey v{} · 100% Offline · Tự cập nhật im lặng",
                    env!("CARGO_PKG_VERSION")
                );
                let _ = add_ctrl(
                    hwnd, h_inst, font, "STATIC", &ver_text, 0, 20, 266, 410, 20, IDC_STATUS,
                );

                let _ = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "BUTTON",
                    "Lưu & Áp dụng",
                    BS_DEFPUSHBUTTON | WS_TABSTOP,
                    210,
                    300,
                    120,
                    32,
                    IDC_SAVE,
                );
                let _ = add_ctrl(
                    hwnd,
                    h_inst,
                    font,
                    "BUTTON",
                    "Đóng",
                    BS_PUSHBUTTON | WS_TABSTOP,
                    340,
                    300,
                    90,
                    32,
                    IDC_CLOSE,
                );
                0
            }
            WM_COMMAND => {
                let id = w_param & 0xFFFF;
                if id == IDC_SAVE {
                    let mut rt = config_path()
                        .map(|p| load_config_with_backup(&p))
                        .unwrap_or_default();
                    let checked = |cid: usize| -> bool {
                        let h = GetDlgItem(hwnd, cid as i32);
                        !h.is_null() && SendMessageW(h, BM_GETCHECK, 0, 0) as usize == BST_CHECKED
                    };
                    let sel = |cid: usize| -> isize {
                        let h = GetDlgItem(hwnd, cid as i32);
                        if h.is_null() {
                            0
                        } else {
                            SendMessageW(h, CB_GETCURSEL, 0, 0)
                        }
                    };
                    rt.vietnamese_enabled = checked(IDC_ENABLED);
                    rt.engine.method = match sel(IDC_METHOD) {
                        1 => InputMethod::Vni,
                        2 => InputMethod::Viqr,
                        _ => InputMethod::Telex,
                    };
                    rt.toggle_hotkey = match sel(IDC_HOTKEY) {
                        1 => ToggleHotkey::CtrlShift,
                        2 => ToggleHotkey::CtrlShiftZ,
                        3 => ToggleHotkey::CtrlShiftE,
                        4 => ToggleHotkey::CtrlAltE,
                        _ => ToggleHotkey::AltZ,
                    };
                    rt.engine.tone_placement = if checked(IDC_MODERN) {
                        TonePlacement::Modern
                    } else {
                        TonePlacement::Classic
                    };
                    rt.engine.smart_restore = checked(IDC_SMART);
                    rt.engine.auto_correct = checked(IDC_AUTOCORR);
                    rt.engine.remote_policy = if sel(IDC_REMOTE) == 1 {
                        RemoteCommitPolicy::LocalSafeCommit
                    } else {
                        RemoteCommitPolicy::PassThroughToRemote
                    };
                    save_config_json(&rt);

                    let tray = TRAY_HWND.load(Ordering::Relaxed) as *mut c_void;
                    if !tray.is_null() {
                        let _ = PostMessageW(tray, WM_COMMAND, IDM_RELOAD, 0);
                    }
                    let st_h = GetDlgItem(hwnd, IDC_STATUS as i32);
                    if !st_h.is_null() {
                        let ok = to_wide("✓ Đã lưu & áp dụng ngay lập tức.");
                        let _ = SetWindowTextW(st_h, ok.as_ptr());
                    }
                    return 0;
                }
                if id == IDC_CLOSE {
                    let _ = DestroyWindow(hwnd);
                    return 0;
                }
                0
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                SETTINGS_HWND.store(0, Ordering::Relaxed);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w_param, l_param),
        }
    }

    pub fn open_settings_window(tray_hwnd: *mut c_void) {
        TRAY_HWND.store(tray_hwnd as usize, Ordering::Relaxed);
        unsafe {
            let existing = SETTINGS_HWND.load(Ordering::Relaxed) as *mut c_void;
            if !existing.is_null() && IsWindow(existing) != 0 {
                let _ = ShowWindow(existing, SW_RESTORE);
                let _ = SetForegroundWindow(existing);
                return;
            }
            let h_inst = GetModuleHandleW(ptr::null());
            let cls = to_wide("VnKeySettingsWindowClass");
            if !REGISTERED.swap(true, Ordering::Relaxed) {
                let wc = WNDCLASSW {
                    style: 0,
                    lpfn_wnd_proc: Some(settings_wnd_proc),
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: h_inst,
                    h_icon: ptr::null_mut(),
                    h_cursor: LoadCursorW(ptr::null_mut(), 32512usize as *const u16),
                    hbr_background: (COLOR_BTNFACE + 1) as *mut c_void,
                    lpsz_menu_name: ptr::null(),
                    lpsz_class_name: cls.as_ptr(),
                };
                let _ = RegisterClassW(&wc);
            }
            let w = 468;
            let h = 382;
            let sx = GetSystemMetrics(SM_CXSCREEN);
            let sy = GetSystemMetrics(SM_CYSCREEN);
            let x = ((sx - w) / 2).max(40);
            let y = ((sy - h) / 2).max(40);
            let title = to_wide(&format!("Cài đặt VnKey v{}", env!("CARGO_PKG_VERSION")));
            let hwnd = CreateWindowExW(
                0,
                cls.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE,
                x,
                y,
                w,
                h,
                ptr::null_mut(),
                ptr::null_mut(),
                h_inst,
                ptr::null_mut(),
            );
            if !hwnd.is_null() {
                SETTINGS_HWND.store(hwnd as usize, Ordering::Relaxed);
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}
