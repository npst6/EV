// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Native Win32 Settings window built directly inside `VnKey.exe` (zero PowerShell, zero WPF
//! GPU/Remote-Desktop crashes, instant hot-reload, DPI-scaled layout, atomic config save).

#[cfg(not(target_os = "windows"))]
pub fn open_native_settings(_tray_hwnd: *mut std::ffi::c_void) {}

/// Current Settings window handle (`0` when closed) so the tray message loop can route
/// `IsDialogMessageW` (Tab / Shift+Tab / Esc keyboard navigation).
#[cfg(not(target_os = "windows"))]
pub fn current_settings_hwnd() -> usize {
    0
}

#[cfg(target_os = "windows")]
pub fn open_native_settings(tray_hwnd: *mut std::ffi::c_void) {
    win32_ui::open_settings_window(tray_hwnd);
}

#[cfg(target_os = "windows")]
pub fn current_settings_hwnd() -> usize {
    win32_ui::SETTINGS_HWND.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code, clippy::upper_case_acronyms)]
mod win32_ui {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use ev_runtime::{
        format_macro_lines, load_config_with_backup, parse_list_lines, parse_macro_lines,
        save_config_atomic, ToggleHotkey,
    };
    use ime_protocol::{InputMethod, RemoteCommitPolicy, TonePlacement};

    const WS_OVERLAPPED: u32 = 0x0000_0000;
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_SYSMENU: u32 = 0x0008_0000;
    const WS_MINIMIZEBOX: u32 = 0x0002_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_CHILD: u32 = 0x4000_0000;
    const WS_TABSTOP: u32 = 0x0001_0000;
    const WS_VSCROLL: u32 = 0x0020_0000;
    const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
    const ES_MULTILINE: u32 = 0x0004;
    const ES_AUTOVSCROLL: u32 = 0x0040;
    const ES_WANTRETURN: u32 = 0x1000;
    const SS_NOPREFIX: u32 = 0x0080;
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
    const IDOK: usize = 1;
    const IDCANCEL: usize = 2;

    const IDM_RELOAD: usize = 1008;
    const IDM_UPDATE_NOW: usize = 1015;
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
    const IDC_MACRO_EN: usize = 2011;
    const IDC_AUTOUPD: usize = 2012;
    const IDC_MACROS: usize = 2013;
    const IDC_APPS: usize = 2014;
    const IDC_HOSTS: usize = 2015;
    const IDC_W_UHORN: usize = 2016;
    const IDC_UPDATE: usize = 2017;
    const IDC_FIX_AUTO: usize = 2018;

    const COLOR_BTNFACE: isize = 15;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;
    const DEFAULT_CHARSET: u32 = 1;
    const FW_NORMAL: i32 = 400;
    const LOGPIXELSY: i32 = 90;
    const CLIENT_W: i32 = 770;
    const CLIENT_H: i32 = 468;

    static REGISTERED: AtomicBool = AtomicBool::new(false);
    pub(super) static SETTINGS_HWND: AtomicUsize = AtomicUsize::new(0);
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

    #[repr(C)]
    struct RECT {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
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
        fn GetDeviceCaps(hdc: *mut c_void, index: i32) -> i32;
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
        fn GetWindowTextW(h_wnd: *mut c_void, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowTextLengthW(h_wnd: *mut c_void) -> i32;
        fn ShowWindow(h_wnd: *mut c_void, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(h_wnd: *mut c_void) -> i32;
        fn DestroyWindow(h_wnd: *mut c_void) -> i32;
        fn IsWindow(h_wnd: *mut c_void) -> i32;
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn LoadCursorW(h_inst: *mut c_void, lp_cursor_name: *const u16) -> *mut c_void;
        fn GetDC(h_wnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(h_wnd: *mut c_void, hdc: *mut c_void) -> i32;
        fn AdjustWindowRectEx(rect: *mut RECT, style: u32, menu: i32, ex_style: u32) -> i32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn config_path() -> Option<std::path::PathBuf> {
        std::env::var("APPDATA")
            .ok()
            .map(|a| std::path::PathBuf::from(a).join("EV").join("config.json"))
    }

    /// System DPI (96 = 100%). `VnKey.exe` declares itself System-DPI-aware at startup, so the
    /// layout must be scaled manually to stay crisp and readable at 125% / 150% / 200%.
    fn system_dpi() -> i32 {
        // SAFETY: `GetDC(NULL)` returns the screen DC, released immediately after the query.
        unsafe {
            let hdc = GetDC(ptr::null_mut());
            if hdc.is_null() {
                return 96;
            }
            let dpi = GetDeviceCaps(hdc, LOGPIXELSY);
            let _ = ReleaseDC(ptr::null_mut(), hdc);
            if (72..=480).contains(&dpi) {
                dpi
            } else {
                96
            }
        }
    }

    fn sc(v: i32) -> i32 {
        v * system_dpi() / 96
    }

    /// Declarative child-control description (96-DPI logical coordinates).
    struct Ctl<'a> {
        cls: &'a str,
        text: &'a str,
        style: u32,
        ex: u32,
        rect: (i32, i32, i32, i32),
        id: usize,
    }

    unsafe fn add(parent: *mut c_void, font: *mut c_void, c: &Ctl<'_>) -> *mut c_void {
        let w_cls = to_wide(c.cls);
        let w_txt = to_wide(c.text);
        let (x, y, w, h) = c.rect;
        let hwnd = CreateWindowExW(
            c.ex,
            w_cls.as_ptr(),
            w_txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | c.style,
            sc(x),
            sc(y),
            sc(w),
            sc(h),
            parent,
            c.id as *mut c_void,
            GetModuleHandleW(ptr::null()),
            ptr::null_mut(),
        );
        if !hwnd.is_null() && !font.is_null() {
            let _ = SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        }
        hwnd
    }

    unsafe fn label(
        parent: *mut c_void,
        font: *mut c_void,
        text: &str,
        rect: (i32, i32, i32, i32),
    ) {
        let _ = add(
            parent,
            font,
            &Ctl {
                cls: "STATIC",
                text,
                style: SS_NOPREFIX,
                ex: 0,
                rect,
                id: 0,
            },
        );
    }

    unsafe fn checkbox(
        parent: *mut c_void,
        font: *mut c_void,
        text: &str,
        y: i32,
        id: usize,
        checked: bool,
    ) {
        let h = add(
            parent,
            font,
            &Ctl {
                cls: "BUTTON",
                text,
                style: BS_AUTOCHECKBOX | WS_TABSTOP,
                ex: 0,
                rect: (20, y, 410, 24),
                id,
            },
        );
        if checked && !h.is_null() {
            let _ = SendMessageW(h, BM_SETCHECK, BST_CHECKED, 0);
        }
    }

    unsafe fn combo(
        parent: *mut c_void,
        font: *mut c_void,
        caption: &str,
        y: i32,
        id: usize,
        items: &[&str],
        selected: usize,
    ) {
        label(parent, font, caption, (20, y + 4, 145, 22));
        let h = add(
            parent,
            font,
            &Ctl {
                cls: "COMBOBOX",
                text: "",
                style: CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP,
                ex: 0,
                rect: (170, y, 260, 160),
                id,
            },
        );
        if h.is_null() {
            return;
        }
        for item in items {
            let w = to_wide(item);
            let _ = SendMessageW(h, CB_ADDSTRING, 0, w.as_ptr() as isize);
        }
        let _ = SendMessageW(h, CB_SETCURSEL, selected, 0);
    }

    unsafe fn text_area(
        parent: *mut c_void,
        font: *mut c_void,
        caption: &str,
        y: i32,
        h: i32,
        id: usize,
        content: &str,
    ) {
        label(parent, font, caption, (450, y, 300, 20));
        let _ = add(
            parent,
            font,
            &Ctl {
                cls: "EDIT",
                text: content,
                style: ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | WS_VSCROLL | WS_TABSTOP,
                ex: WS_EX_CLIENTEDGE,
                rect: (450, y + 22, 300, h),
                id,
            },
        );
    }

    unsafe fn read_text(hwnd: *mut c_void, id: usize) -> String {
        let h = GetDlgItem(hwnd, id as i32);
        if h.is_null() {
            return String::new();
        }
        let len = GetWindowTextLengthW(h).clamp(0, 1_000_000);
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n.min(buf.len())])
    }

    unsafe fn set_status(hwnd: *mut c_void, text: &str) {
        let h = GetDlgItem(hwnd, IDC_STATUS as i32);
        if !h.is_null() {
            let w = to_wide(text);
            let _ = SetWindowTextW(h, w.as_ptr());
        }
    }

    unsafe fn build_controls(hwnd: *mut c_void) {
        let mut font = UI_FONT.load(Ordering::Relaxed) as *mut c_void;
        if font.is_null() {
            let face = to_wide("Segoe UI");
            font = CreateFontW(
                -sc(15),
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

        checkbox(
            hwnd,
            font,
            "Bật gõ Tiếng Việt (tự nhớ V/E theo từng ứng dụng)",
            18,
            IDC_ENABLED,
            rt.vietnamese_enabled,
        );
        let m_idx = match rt.engine.method {
            InputMethod::Vni => 1,
            InputMethod::Viqr => 2,
            _ => 0,
        };
        combo(
            hwnd,
            font,
            "Kiểu gõ:",
            54,
            IDC_METHOD,
            &["Telex (Mặc định)", "VNI", "VIQR"],
            m_idx,
        );
        let hk_idx = match rt.toggle_hotkey {
            ToggleHotkey::CtrlShift => 1,
            ToggleHotkey::CtrlShiftZ => 2,
            ToggleHotkey::CtrlShiftE => 3,
            ToggleHotkey::CtrlAltE => 4,
            ToggleHotkey::AltZ => 0,
        };
        combo(
            hwnd,
            font,
            "Phím tắt V ↔ E:",
            90,
            IDC_HOTKEY,
            &[
                "Alt + Z (Mặc định)",
                "Ctrl + Shift",
                "Ctrl + Shift + Z",
                "Ctrl + Shift + E",
                "Ctrl + Alt + E",
            ],
            hk_idx,
        );
        checkbox(
            hwnd,
            font,
            "Đặt dấu kiểu mới (hoà, khoẻ, thuý)",
            128,
            IDC_MODERN,
            rt.engine.tone_placement == TonePlacement::Modern,
        );
        checkbox(
            hwnd,
            font,
            "Smart Restore (giữ nguyên từ Tiếng Anh và code)",
            158,
            IDC_SMART,
            rt.engine.smart_restore,
        );
        checkbox(
            hwnd,
            font,
            "Tự động sửa lỗi chính tả",
            188,
            IDC_AUTOCORR,
            rt.engine.auto_correct,
        );
        checkbox(
            hwnd,
            font,
            "Bật gõ tắt (danh sách bên phải)",
            218,
            IDC_MACRO_EN,
            rt.macro_enabled,
        );
        checkbox(
            hwnd,
            font,
            "Tự động cập nhật bản mới (6 giờ/lần)",
            248,
            IDC_AUTOUPD,
            rt.auto_update,
        );
        checkbox(
            hwnd,
            font,
            "Gõ phím W đứng riêng ra chữ ư (Telex mở rộng)",
            278,
            IDC_W_UHORN,
            rt.engine.w_standalone_u_horn,
        );
        checkbox(
            hwnd,
            font,
            "Sửa lỗi gợi ý thanh địa chỉ trình duyệt (Chrome/Edge)",
            308,
            IDC_FIX_AUTO,
            rt.fix_autocomplete,
        );
        let rm_idx = match rt.engine.remote_policy {
            RemoteCommitPolicy::LocalSafeCommit => 1,
            RemoteCommitPolicy::PassThroughToRemote => 0,
        };
        combo(
            hwnd,
            font,
            "Điều khiển từ xa:",
            342,
            IDC_REMOTE,
            &["Nhường máy từ xa gõ (Mặc định)", "Gõ dấu ngay tại máy này"],
            rm_idx,
        );
        let ver_text = format!(
            "VnKey v{} · 100% Offline · Esc để đóng",
            env!("CARGO_PKG_VERSION")
        );
        let _ = add(
            hwnd,
            font,
            &Ctl {
                cls: "STATIC",
                text: &ver_text,
                style: SS_NOPREFIX,
                ex: 0,
                rect: (20, 384, 420, 32),
                id: IDC_STATUS,
            },
        );
        let _ = add(
            hwnd,
            font,
            &Ctl {
                cls: "BUTTON",
                text: "Kiểm tra && Cập nhật ngay",
                style: BS_PUSHBUTTON | WS_TABSTOP,
                ex: 0,
                rect: (20, 422, 195, 32),
                id: IDC_UPDATE,
            },
        );

        text_area(
            hwnd,
            font,
            "Gõ tắt — mỗi dòng: viết tắt = nội dung",
            14,
            128,
            IDC_MACROS,
            &format_macro_lines(&rt.macros),
        );
        text_area(
            hwnd,
            font,
            "Ứng dụng luôn gõ tiếng Anh (mỗi dòng 1 tên .exe)",
            172,
            62,
            IDC_APPS,
            &rt.bypass_apps.join("\r\n"),
        );
        text_area(
            hwnd,
            font,
            "Tên máy từ xa (tab trình duyệt trùng tên sẽ tự nhường)",
            264,
            56,
            IDC_HOSTS,
            &rt.remote_hosts.join("\r\n"),
        );

        let _ = add(
            hwnd,
            font,
            &Ctl {
                cls: "BUTTON",
                text: "Lưu && Áp dụng",
                style: BS_DEFPUSHBUTTON | WS_TABSTOP,
                ex: 0,
                rect: (520, 422, 130, 32),
                id: IDC_SAVE,
            },
        );
        let _ = add(
            hwnd,
            font,
            &Ctl {
                cls: "BUTTON",
                text: "Đóng",
                style: BS_PUSHBUTTON | WS_TABSTOP,
                ex: 0,
                rect: (660, 422, 90, 32),
                id: IDC_CLOSE,
            },
        );
    }

    unsafe fn save_from_controls(hwnd: *mut c_void) {
        let Some(path) = config_path() else {
            set_status(hwnd, "✗ Không tìm thấy thư mục %APPDATA%.");
            return;
        };
        let mut rt = load_config_with_backup(&path);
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
        rt.macro_enabled = checked(IDC_MACRO_EN);
        rt.auto_update = checked(IDC_AUTOUPD);
        rt.engine.w_standalone_u_horn = checked(IDC_W_UHORN);
        rt.fix_autocomplete = checked(IDC_FIX_AUTO);
        rt.engine.remote_policy = if sel(IDC_REMOTE) == 1 {
            RemoteCommitPolicy::LocalSafeCommit
        } else {
            RemoteCommitPolicy::PassThroughToRemote
        };
        rt.macros = parse_macro_lines(&read_text(hwnd, IDC_MACROS));
        rt.bypass_apps = parse_list_lines(&read_text(hwnd, IDC_APPS));
        rt.remote_hosts = parse_list_lines(&read_text(hwnd, IDC_HOSTS));

        match save_config_atomic(&path, &rt) {
            Ok(()) => {
                let tray = TRAY_HWND.load(Ordering::Relaxed) as *mut c_void;
                if !tray.is_null() {
                    let _ = PostMessageW(tray, WM_COMMAND, IDM_RELOAD, 0);
                }
                set_status(
                    hwnd,
                    &format!(
                        "✓ Đã lưu & áp dụng ({} gõ tắt, {} ứng dụng, {} máy từ xa).",
                        rt.macros.len(),
                        rt.bypass_apps.len(),
                        rt.remote_hosts.len()
                    ),
                );
            }
            Err(e) => set_status(hwnd, &format!("✗ Không lưu được cài đặt: {e}")),
        }
    }

    unsafe extern "system" fn settings_wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        match msg {
            WM_CREATE => {
                build_controls(hwnd);
                0
            }
            WM_COMMAND => {
                let id = w_param & 0xFFFF;
                if id == IDC_SAVE || id == IDOK {
                    save_from_controls(hwnd);
                } else if id == IDC_UPDATE {
                    let tray = TRAY_HWND.load(Ordering::Relaxed) as *mut c_void;
                    if !tray.is_null() {
                        let _ = PostMessageW(tray, WM_COMMAND, IDM_UPDATE_NOW, 0);
                        set_status(hwnd, "Đang kiểm tra / cài bản cập nhật mới nhất…");
                    }
                } else if id == IDC_CLOSE || id == IDCANCEL {
                    let _ = DestroyWindow(hwnd);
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
        // SAFETY: Standard Win32 window class registration / creation with null-checked handles.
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
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: sc(CLIENT_W),
                bottom: sc(CLIENT_H),
            };
            let _ = AdjustWindowRectEx(&mut rc, style, 0, 0);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let sx = GetSystemMetrics(SM_CXSCREEN);
            let sy = GetSystemMetrics(SM_CYSCREEN);
            let x = ((sx - w) / 2).max(0);
            let y = ((sy - h) / 2).max(0);
            let title = to_wide(&format!("Cài đặt VnKey v{}", env!("CARGO_PKG_VERSION")));
            let hwnd = CreateWindowExW(
                0,
                cls.as_ptr(),
                title.as_ptr(),
                style,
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
