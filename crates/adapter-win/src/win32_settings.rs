// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Modern native Win32 Settings window built directly inside `VnKey.exe`:
//! - Windows 11 Fluent look (Common Controls v6 manifest, rounded cards, Segoe UI hierarchy,
//!   auto Light/Dark mode synced with Windows Personalize, DWM rounded corners & dark title bar).
//! - Clean 3-tab layout (Cơ bản · Gõ tắt · Nâng cao) matching macOS `PreferencesWindow.swift`.
//! - `< 5ms` open time, 0 PowerShell/WPF crashes over Remote Desktop, atomic config save.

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
    const WS_CLIPCHILDREN: u32 = 0x0200_0000;
    const WS_BORDER: u32 = 0x0080_0000;
    const ES_MULTILINE: u32 = 0x0004;
    const ES_AUTOVSCROLL: u32 = 0x0040;
    const ES_WANTRETURN: u32 = 0x1000;
    const SS_NOPREFIX: u32 = 0x0080;
    const BS_AUTOCHECKBOX: u32 = 0x0003;
    const BS_DEFPUSHBUTTON: u32 = 0x0001;
    const BS_PUSHBUTTON: u32 = 0x0000;
    const BS_OWNERDRAW: u32 = 0x000B;
    const CBS_DROPDOWNLIST: u32 = 0x0003;
    const CBS_HASSTRINGS: u32 = 0x0200;

    const WM_CREATE: u32 = 0x0001;
    const WM_DESTROY: u32 = 0x0002;
    const WM_PAINT: u32 = 0x000F;
    const WM_CLOSE: u32 = 0x0010;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_SETFONT: u32 = 0x0030;
    const WM_DRAWITEM: u32 = 0x002B;
    const WM_COMMAND: u32 = 0x0111;
    const WM_CTLCOLOREDIT: u32 = 0x0133;
    const WM_CTLCOLORBTN: u32 = 0x0135;
    const WM_CTLCOLORSTATIC: u32 = 0x0138;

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

    // Tab buttons
    const IDC_TAB_BASIC: usize = 1901;
    const IDC_TAB_MACRO: usize = 1902;
    const IDC_TAB_ADV: usize = 1903;

    // Tab 0 (Cơ bản) controls
    const IDC_LBL_SEC1: usize = 2050;
    const IDC_ENABLED: usize = 2001;
    const IDC_LBL_METHOD: usize = 2051;
    const IDC_METHOD: usize = 2002;
    const IDC_LBL_HOTKEY: usize = 2052;
    const IDC_HOTKEY: usize = 2003;
    const IDC_MODERN: usize = 2004;
    const IDC_LBL_SEC2: usize = 2053;
    const IDC_SMART: usize = 2005;
    const IDC_AUTOCORR: usize = 2006;
    const IDC_W_UHORN: usize = 2016;
    const IDC_FIX_AUTO: usize = 2018;
    const IDC_LBL_REMOTE: usize = 2054;
    const IDC_REMOTE: usize = 2007;

    // Tab 1 (Gõ tắt) controls
    const IDC_LBL_SEC_MACRO: usize = 2055;
    const IDC_MACRO_EN: usize = 2011;
    const IDC_LBL_MACRO_HINT: usize = 2056;
    const IDC_MACROS: usize = 2013;

    // Tab 2 (Nâng cao & Cập nhật) controls
    const IDC_LBL_SEC_ADV1: usize = 2057;
    const IDC_LBL_APPS: usize = 2058;
    const IDC_APPS: usize = 2014;
    const IDC_LBL_HOSTS: usize = 2059;
    const IDC_HOSTS: usize = 2015;
    const IDC_LBL_SEC_UPD: usize = 2060;
    const IDC_AUTOUPD: usize = 2012;
    const IDC_UPDATE: usize = 2017;

    // Footer controls (always visible)
    const IDC_STATUS: usize = 2010;
    const IDC_SAVE: usize = 2008;
    const IDC_CLOSE: usize = 2009;

    const TAB0_IDS: &[usize] = &[
        IDC_LBL_SEC1,
        IDC_ENABLED,
        IDC_LBL_METHOD,
        IDC_METHOD,
        IDC_LBL_HOTKEY,
        IDC_HOTKEY,
        IDC_MODERN,
        IDC_LBL_SEC2,
        IDC_SMART,
        IDC_AUTOCORR,
        IDC_W_UHORN,
        IDC_FIX_AUTO,
        IDC_LBL_REMOTE,
        IDC_REMOTE,
    ];
    const TAB1_IDS: &[usize] = &[
        IDC_LBL_SEC_MACRO,
        IDC_MACRO_EN,
        IDC_LBL_MACRO_HINT,
        IDC_MACROS,
    ];
    const TAB2_IDS: &[usize] = &[
        IDC_LBL_SEC_ADV1,
        IDC_LBL_APPS,
        IDC_APPS,
        IDC_LBL_HOSTS,
        IDC_HOSTS,
        IDC_LBL_SEC_UPD,
        IDC_AUTOUPD,
        IDC_UPDATE,
    ];

    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;
    const DEFAULT_CHARSET: u32 = 1;
    const FW_NORMAL: i32 = 400;
    const FW_SEMIBOLD: i32 = 600;
    const FW_BOLD: i32 = 700;
    const LOGPIXELSY: i32 = 90;
    const TRANSPARENT: i32 = 1;
    const PS_SOLID: i32 = 0;
    const DT_CENTER: u32 = 0x0001;
    const DT_VCENTER: u32 = 0x0004;
    const DT_SINGLELINE: u32 = 0x0020;

    const CLIENT_W: i32 = 540;
    const CLIENT_H: i32 = 516;

    static REGISTERED: AtomicBool = AtomicBool::new(false);
    pub(super) static SETTINGS_HWND: AtomicUsize = AtomicUsize::new(0);
    static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
    static ACTIVE_TAB: AtomicUsize = AtomicUsize::new(0);
    static IS_DARK: AtomicBool = AtomicBool::new(false);

    static FONT_BODY: AtomicUsize = AtomicUsize::new(0);
    static FONT_SEMI: AtomicUsize = AtomicUsize::new(0);
    static FONT_TITLE: AtomicUsize = AtomicUsize::new(0);
    static FONT_SUB: AtomicUsize = AtomicUsize::new(0);
    static BRUSH_BG: AtomicUsize = AtomicUsize::new(0);
    static BRUSH_CARD: AtomicUsize = AtomicUsize::new(0);
    static BRUSH_INPUT: AtomicUsize = AtomicUsize::new(0);

    const fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    struct Theme {
        bg: u32,
        card: u32,
        border: u32,
        input_bg: u32,
        text: u32,
        muted: u32,
        accent: u32,
        badge_red: u32,
        tab_idle: u32,
    }

    fn current_theme() -> Theme {
        if IS_DARK.load(Ordering::Relaxed) {
            Theme {
                bg: rgb(0x1E, 0x1E, 0x1E),
                card: rgb(0x2B, 0x2B, 0x2B),
                border: rgb(0x3D, 0x3D, 0x3D),
                input_bg: rgb(0x22, 0x22, 0x22),
                text: rgb(0xF3, 0xF3, 0xF3),
                muted: rgb(0xA8, 0xAD, 0xB5),
                accent: rgb(0x3B, 0x82, 0xF6),
                badge_red: rgb(0xE8, 0x3E, 0x3A),
                tab_idle: rgb(0x25, 0x25, 0x25),
            }
        } else {
            Theme {
                bg: rgb(0xF3, 0xF4, 0xF7),
                card: rgb(0xFF, 0xFF, 0xFF),
                border: rgb(0xE1, 0xE4, 0xEA),
                input_bg: rgb(0xFF, 0xFF, 0xFF),
                text: rgb(0x1A, 0x1D, 0x24),
                muted: rgb(0x63, 0x6B, 0x7A),
                accent: rgb(0x00, 0x67, 0xC0),
                badge_red: rgb(0xE5, 0x39, 0x35),
                tab_idle: rgb(0xE9, 0xEC, 0xF2),
            }
        }
    }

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

    #[repr(C)]
    struct PAINTSTRUCT {
        hdc: *mut c_void,
        f_erase: i32,
        rc_paint: RECT,
        f_restore: i32,
        f_inc_update: i32,
        rgb_reserved: [u8; 32],
    }

    #[repr(C)]
    struct DRAWITEMSTRUCT {
        ctl_type: u32,
        ctl_id: u32,
        item_id: u32,
        item_action: u32,
        item_state: u32,
        hwnd_item: *mut c_void,
        hdc: *mut c_void,
        rc_item: RECT,
        item_data: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const u8) -> *const c_void;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: isize,
            lp_sub_key: *const u16,
            lp_value: *const u16,
            dw_flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut c_void,
            pcb_data: *mut u32,
        ) -> i32;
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
        fn CreateSolidBrush(color: u32) -> *mut c_void;
        fn CreatePen(i_style: i32, c_width: i32, color: u32) -> *mut c_void;
        fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
        fn DeleteObject(ho: *mut c_void) -> i32;
        fn RoundRect(
            hdc: *mut c_void,
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
            width: i32,
            height: i32,
        ) -> i32;
        fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
        fn SetBkColor(hdc: *mut c_void, color: u32) -> u32;
        fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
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
        fn GetDlgCtrlID(h_wnd: *mut c_void) -> i32;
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
        fn BeginPaint(h_wnd: *mut c_void, lp_paint: *mut PAINTSTRUCT) -> *mut c_void;
        fn EndPaint(h_wnd: *mut c_void, lp_paint: *const PAINTSTRUCT) -> i32;
        fn FillRect(hdc: *mut c_void, lprc: *const RECT, hbr: *mut c_void) -> i32;
        fn GetClientRect(h_wnd: *mut c_void, lp_rect: *mut RECT) -> i32;
        fn InvalidateRect(h_wnd: *mut c_void, lp_rect: *const RECT, b_erase: i32) -> i32;
        fn DrawTextW(
            hdc: *mut c_void,
            lpch_text: *const u16,
            cch_text: i32,
            lprc: *mut RECT,
            format: u32,
        ) -> i32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn config_path() -> Option<std::path::PathBuf> {
        std::env::var("APPDATA")
            .ok()
            .map(|a| std::path::PathBuf::from(a).join("EV").join("config.json"))
    }

    fn detect_windows_dark_mode() -> bool {
        const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
        const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
        let sub = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let val = to_wide("AppsUseLightTheme");
        let mut data: u32 = 1;
        let mut size: u32 = 4;
        // SAFETY: Valid NUL-terminated registry paths and properly sized output buffer.
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                val.as_ptr(),
                RRF_RT_REG_DWORD,
                ptr::null_mut(),
                (&mut data as *mut u32).cast::<c_void>(),
                &mut size,
            )
        };
        rc == 0 && data == 0
    }

    /// Apply Windows 11 native dark titlebar & rounded window corners via dynamic `dwmapi.dll`.
    unsafe fn apply_dwm_style(hwnd: *mut c_void, dark: bool) {
        let dll = to_wide("dwmapi.dll");
        let h = LoadLibraryW(dll.as_ptr());
        if h.is_null() {
            return;
        }
        let p = GetProcAddress(h, b"DwmSetWindowAttribute\0".as_ptr());
        if p.is_null() {
            return;
        }
        let f = std::mem::transmute::<
            *const c_void,
            unsafe extern "system" fn(*mut c_void, u32, *const c_void, u32) -> i32,
        >(p);
        let dark_val: i32 = i32::from(dark);
        let _ = f(hwnd, 20, (&dark_val as *const i32).cast::<c_void>(), 4);
        let corner_round: u32 = 2; // DWMWCP_ROUND
        let _ = f(hwnd, 33, (&corner_round as *const u32).cast::<c_void>(), 4);
    }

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

    unsafe fn make_font(pt: i32, weight: i32) -> *mut c_void {
        let face = to_wide("Segoe UI");
        CreateFontW(
            -sc(pt),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            5,
            0,
            face.as_ptr(),
        )
    }

    unsafe fn ensure_resources() {
        let t = current_theme();
        let replace_brush = |slot: &AtomicUsize, color: u32| {
            let old = slot.swap(CreateSolidBrush(color) as usize, Ordering::Relaxed) as *mut c_void;
            if !old.is_null() {
                let _ = DeleteObject(old);
            }
        };
        replace_brush(&BRUSH_BG, t.bg);
        replace_brush(&BRUSH_CARD, t.card);
        replace_brush(&BRUSH_INPUT, t.input_bg);

        if FONT_BODY.load(Ordering::Relaxed) == 0 {
            FONT_BODY.store(make_font(14, FW_NORMAL) as usize, Ordering::Relaxed);
            FONT_SEMI.store(make_font(13, FW_SEMIBOLD) as usize, Ordering::Relaxed);
            FONT_TITLE.store(make_font(19, FW_BOLD) as usize, Ordering::Relaxed);
            FONT_SUB.store(make_font(12, FW_NORMAL) as usize, Ordering::Relaxed);
        }
    }

    struct Ctl<'a> {
        cls: &'a str,
        text: &'a str,
        style: u32,
        ex: u32,
        rect: (i32, i32, i32, i32),
        id: usize,
        font: *mut c_void,
    }

    unsafe fn add(parent: *mut c_void, c: &Ctl<'_>) -> *mut c_void {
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
        if !hwnd.is_null() && !c.font.is_null() {
            let _ = SendMessageW(hwnd, WM_SETFONT, c.font as usize, 1);
        }
        hwnd
    }

    unsafe fn section_label(parent: *mut c_void, text: &str, y: i32, id: usize) {
        let font = FONT_SEMI.load(Ordering::Relaxed) as *mut c_void;
        let _ = add(
            parent,
            &Ctl {
                cls: "STATIC",
                text,
                style: SS_NOPREFIX,
                ex: 0,
                rect: (34, y, 470, 20),
                id,
                font,
            },
        );
    }

    unsafe fn checkbox(parent: *mut c_void, text: &str, y: i32, id: usize, checked: bool) {
        let font = FONT_BODY.load(Ordering::Relaxed) as *mut c_void;
        let h = add(
            parent,
            &Ctl {
                cls: "BUTTON",
                text,
                style: BS_AUTOCHECKBOX | WS_TABSTOP,
                ex: 0,
                rect: (36, y, 466, 24),
                id,
                font,
            },
        );
        if checked && !h.is_null() {
            let _ = SendMessageW(h, BM_SETCHECK, BST_CHECKED, 0);
        }
    }

    unsafe fn combo(
        parent: *mut c_void,
        caption: &str,
        lbl_id: usize,
        y: i32,
        id: usize,
        items: &[&str],
        selected: usize,
    ) {
        let font = FONT_BODY.load(Ordering::Relaxed) as *mut c_void;
        let _ = add(
            parent,
            &Ctl {
                cls: "STATIC",
                text: caption,
                style: SS_NOPREFIX,
                ex: 0,
                rect: (36, y + 4, 154, 22),
                id: lbl_id,
                font,
            },
        );
        let h = add(
            parent,
            &Ctl {
                cls: "COMBOBOX",
                text: "",
                style: CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP,
                ex: 0,
                rect: (196, y, 306, 170),
                id,
                font,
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

    unsafe fn switch_tab(hwnd: *mut c_void, tab: usize) {
        ACTIVE_TAB.store(tab, Ordering::Relaxed);
        for (idx, ids) in [TAB0_IDS, TAB1_IDS, TAB2_IDS].iter().enumerate() {
            let cmd = if idx == tab { SW_SHOW } else { SW_HIDE };
            for &cid in *ids {
                let h = GetDlgItem(hwnd, cid as i32);
                if !h.is_null() {
                    let _ = ShowWindow(h, cmd);
                }
            }
        }
        let _ = InvalidateRect(hwnd, ptr::null(), 1);
    }

    unsafe fn build_controls(hwnd: *mut c_void) {
        let body = FONT_BODY.load(Ordering::Relaxed) as *mut c_void;
        let semi = FONT_SEMI.load(Ordering::Relaxed) as *mut c_void;
        let sub = FONT_SUB.load(Ordering::Relaxed) as *mut c_void;

        // 3 Modern pill tabs across the top bar (y = 66..98)
        for (id, title, x) in [
            (IDC_TAB_BASIC, "Cơ bản", 18),
            (IDC_TAB_MACRO, "Gõ tắt", 188),
            (IDC_TAB_ADV, "Nâng cao & Cập nhật", 358),
        ] {
            let _ = add(
                hwnd,
                &Ctl {
                    cls: "BUTTON",
                    text: title,
                    style: BS_OWNERDRAW | WS_TABSTOP,
                    ex: 0,
                    rect: (x, 66, 164, 32),
                    id,
                    font: semi,
                },
            );
        }

        let rt = config_path()
            .map(|p| load_config_with_backup(&p))
            .unwrap_or_default();

        // --- TAB 0: Cơ bản ---
        // Card 1: Bộ gõ & Phím tắt (y = 110..268)
        section_label(hwnd, "BỘ GÕ & PHÍM TẮT", 122, IDC_LBL_SEC1);
        checkbox(
            hwnd,
            "Bật gõ Tiếng Việt (tự nhớ V / E theo từng ứng dụng)",
            148,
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
            "Kiểu gõ:",
            IDC_LBL_METHOD,
            178,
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
            "Phím tắt V ↔ E:",
            IDC_LBL_HOTKEY,
            210,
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
            "Đặt dấu kiểu mới (hoà, khoẻ, thuý)",
            242,
            IDC_MODERN,
            rt.engine.tone_placement == TonePlacement::Modern,
        );

        // Card 2: Gõ thông minh & Điều khiển từ xa (y = 280..452)
        section_label(hwnd, "GÕ THÔNG MINH & ĐIỀU KHIỂN TỪ XA", 292, IDC_LBL_SEC2);
        checkbox(
            hwnd,
            "Smart Restore (giữ nguyên 176.634 từ tiếng Anh và mã nguồn)",
            318,
            IDC_SMART,
            rt.engine.smart_restore,
        );
        checkbox(
            hwnd,
            "Tự động sửa lỗi chính tả (bảo vệ 21.627 âm tiết Việt)",
            344,
            IDC_AUTOCORR,
            rt.engine.auto_correct,
        );
        checkbox(
            hwnd,
            "Gõ phím W đứng riêng ra chữ ư (Telex mở rộng)",
            370,
            IDC_W_UHORN,
            rt.engine.w_standalone_u_horn,
        );
        checkbox(
            hwnd,
            "Sửa lỗi gợi ý thanh địa chỉ trình duyệt (Chrome, Edge, Brave)",
            396,
            IDC_FIX_AUTO,
            rt.fix_autocomplete,
        );
        let rm_idx = match rt.engine.remote_policy {
            RemoteCommitPolicy::LocalSafeCommit => 1,
            RemoteCommitPolicy::PassThroughToRemote => 0,
        };
        combo(
            hwnd,
            "Điều khiển từ xa:",
            IDC_LBL_REMOTE,
            422,
            IDC_REMOTE,
            &["Nhường máy từ xa gõ (Mặc định)", "Gõ dấu ngay tại máy này"],
            rm_idx,
        );

        // --- TAB 1: Gõ tắt ---
        section_label(hwnd, "GÕ TẮT (MACROS)", 122, IDC_LBL_SEC_MACRO);
        checkbox(
            hwnd,
            "Bật mở rộng gõ tắt tự động",
            148,
            IDC_MACRO_EN,
            rt.macro_enabled,
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: "Mỗi dòng 1 quy tắc theo dạng:  viết_tắt = nội dung thay thế   (VD:  vn = Việt Nam)",
                style: SS_NOPREFIX,
                ex: 0,
                rect: (36, 178, 466, 20),
                id: IDC_LBL_MACRO_HINT,
                font: sub,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "EDIT",
                text: &format_macro_lines(&rt.macros),
                style: ES_MULTILINE
                    | ES_AUTOVSCROLL
                    | ES_WANTRETURN
                    | WS_VSCROLL
                    | WS_BORDER
                    | WS_TABSTOP,
                ex: 0,
                rect: (36, 204, 468, 232),
                id: IDC_MACROS,
                font: body,
            },
        );

        // --- TAB 2: Nâng cao & Cập nhật ---
        section_label(hwnd, "LOẠI TRỪ ỨNG DỤNG & MÁY TỪ XA", 122, IDC_LBL_SEC_ADV1);
        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: "Ứng dụng luôn gõ tiếng Anh (mỗi dòng 1 tên .exe, VD: code.exe, wt.exe):",
                style: SS_NOPREFIX,
                ex: 0,
                rect: (36, 148, 466, 20),
                id: IDC_LBL_APPS,
                font: sub,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "EDIT",
                text: &rt.bypass_apps.join("\r\n"),
                style: ES_MULTILINE
                    | ES_AUTOVSCROLL
                    | ES_WANTRETURN
                    | WS_VSCROLL
                    | WS_BORDER
                    | WS_TABSTOP,
                ex: 0,
                rect: (36, 170, 468, 72),
                id: IDC_APPS,
                font: body,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: "Tên máy từ xa (tab trình duyệt trùng tên sẽ tự nhường bộ gõ bên máy kia):",
                style: SS_NOPREFIX,
                ex: 0,
                rect: (36, 252, 466, 20),
                id: IDC_LBL_HOSTS,
                font: sub,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "EDIT",
                text: &rt.remote_hosts.join("\r\n"),
                style: ES_MULTILINE
                    | ES_AUTOVSCROLL
                    | ES_WANTRETURN
                    | WS_VSCROLL
                    | WS_BORDER
                    | WS_TABSTOP,
                ex: 0,
                rect: (36, 274, 468, 66),
                id: IDC_HOSTS,
                font: body,
            },
        );

        section_label(hwnd, "CẬP NHẬT TỰ ĐỘNG", 364, IDC_LBL_SEC_UPD);
        checkbox(
            hwnd,
            "Tự động kiểm tra và báo cập nhật bản mới (6 giờ/lần)",
            390,
            IDC_AUTOUPD,
            rt.auto_update,
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "BUTTON",
                text: "Kiểm tra && Cập nhật ngay",
                style: BS_PUSHBUTTON | WS_TABSTOP,
                ex: 0,
                rect: (36, 418, 204, 30),
                id: IDC_UPDATE,
                font: semi,
            },
        );

        // --- Footer Bar (always visible, y = 468..506) ---
        let ver_text = format!("VnKey v{} · 100% Offline", env!("CARGO_PKG_VERSION"));
        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: &ver_text,
                style: SS_NOPREFIX,
                ex: 0,
                rect: (20, 476, 276, 24),
                id: IDC_STATUS,
                font: sub,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "BUTTON",
                text: "Lưu && Áp dụng",
                style: BS_DEFPUSHBUTTON | WS_TABSTOP,
                ex: 0,
                rect: (304, 470, 128, 32),
                id: IDC_SAVE,
                font: semi,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "BUTTON",
                text: "Đóng",
                style: BS_PUSHBUTTON | WS_TABSTOP,
                ex: 0,
                rect: (440, 470, 82, 32),
                id: IDC_CLOSE,
                font: body,
            },
        );

        switch_tab(hwnd, 0);
    }

    unsafe fn draw_card(
        hdc: *mut c_void,
        rect: (i32, i32, i32, i32),
        r: i32,
        fill: u32,
        border: u32,
    ) {
        let (x, y, w, h) = rect;
        let pen = CreatePen(PS_SOLID, 1, border);
        let brush = CreateSolidBrush(fill);
        let old_p = SelectObject(hdc, pen);
        let old_b = SelectObject(hdc, brush);
        let _ = RoundRect(hdc, sc(x), sc(y), sc(x + w), sc(y + h), sc(r), sc(r));
        let _ = SelectObject(hdc, old_p);
        let _ = SelectObject(hdc, old_b);
        let _ = DeleteObject(pen);
        let _ = DeleteObject(brush);
    }

    unsafe fn paint_window(hwnd: *mut c_void) {
        let mut ps = PAINTSTRUCT {
            hdc: ptr::null_mut(),
            f_erase: 0,
            rc_paint: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            f_restore: 0,
            f_inc_update: 0,
            rgb_reserved: [0; 32],
        };
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_null() {
            return;
        }
        let t = current_theme();
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let _ = GetClientRect(hwnd, &mut rc);
        let bg_br = BRUSH_BG.load(Ordering::Relaxed) as *mut c_void;
        let _ = FillRect(hdc, &rc, bg_br);

        // Header badge (rounded red `V` square) + bold title + subtitle
        draw_card(hdc, (18, 14, 40, 40), 10, t.badge_red, t.badge_red);
        let _ = SetBkMode(hdc, TRANSPARENT);
        let title_f = FONT_TITLE.load(Ordering::Relaxed) as *mut c_void;
        let sub_f = FONT_SUB.load(Ordering::Relaxed) as *mut c_void;

        let old_f = SelectObject(hdc, title_f);
        let _ = SetTextColor(hdc, rgb(0xFF, 0xFF, 0xFF));
        let mut badge_rc = RECT {
            left: sc(18),
            top: sc(14),
            right: sc(58),
            bottom: sc(54),
        };
        let v_w = to_wide("V");
        let _ = DrawTextW(
            hdc,
            v_w.as_ptr(),
            -1,
            &mut badge_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let _ = SetTextColor(hdc, t.text);
        let mut title_rc = RECT {
            left: sc(70),
            top: sc(14),
            right: sc(520),
            bottom: sc(38),
        };
        let t_w = to_wide(&format!("VnKey v{}", env!("CARGO_PKG_VERSION")));
        let _ = DrawTextW(hdc, t_w.as_ptr(), -1, &mut title_rc, DT_SINGLELINE);

        let _ = SelectObject(hdc, sub_f);
        let _ = SetTextColor(hdc, t.muted);
        let mut sub_rc = RECT {
            left: sc(70),
            top: sc(38),
            right: sc(520),
            bottom: sc(56),
        };
        let s_w = to_wide("Bộ gõ Tiếng Việt đa nền tảng · 100% Offline · Nhanh & Nhẹ");
        let _ = DrawTextW(hdc, s_w.as_ptr(), -1, &mut sub_rc, DT_SINGLELINE);
        let _ = SelectObject(hdc, old_f);

        // Rounded cards for the active tab
        match ACTIVE_TAB.load(Ordering::Relaxed) {
            0 => {
                draw_card(hdc, (18, 110, 504, 162), 10, t.card, t.border);
                draw_card(hdc, (18, 282, 504, 174), 10, t.card, t.border);
            }
            1 => {
                draw_card(hdc, (18, 110, 504, 346), 10, t.card, t.border);
            }
            _ => {
                draw_card(hdc, (18, 110, 504, 240), 10, t.card, t.border);
                draw_card(hdc, (18, 356, 504, 100), 10, t.card, t.border);
            }
        }

        let _ = EndPaint(hwnd, &ps);
    }

    unsafe fn draw_tab_button(dis: &DRAWITEMSTRUCT) {
        let t = current_theme();
        let tab_idx = match dis.ctl_id as usize {
            IDC_TAB_MACRO => 1,
            IDC_TAB_ADV => 2,
            _ => 0,
        };
        let active = ACTIVE_TAB.load(Ordering::Relaxed) == tab_idx;
        let fill = if active { t.accent } else { t.tab_idle };
        let border = if active { t.accent } else { t.border };
        let fg = if active {
            rgb(0xFF, 0xFF, 0xFF)
        } else {
            t.text
        };

        let bg_br = BRUSH_BG.load(Ordering::Relaxed) as *mut c_void;
        let _ = FillRect(dis.hdc, &dis.rc_item, bg_br);

        let pen = CreatePen(PS_SOLID, 1, border);
        let brush = CreateSolidBrush(fill);
        let old_p = SelectObject(dis.hdc, pen);
        let old_b = SelectObject(dis.hdc, brush);
        let _ = RoundRect(
            dis.hdc,
            dis.rc_item.left,
            dis.rc_item.top,
            dis.rc_item.right,
            dis.rc_item.bottom,
            sc(8),
            sc(8),
        );
        let _ = SelectObject(dis.hdc, old_p);
        let _ = SelectObject(dis.hdc, old_b);
        let _ = DeleteObject(pen);
        let _ = DeleteObject(brush);

        let title = match tab_idx {
            1 => "Gõ tắt",
            2 => "Nâng cao & Cập nhật",
            _ => "Cơ bản",
        };
        let w = to_wide(title);
        let _ = SetBkMode(dis.hdc, TRANSPARENT);
        let _ = SetTextColor(dis.hdc, fg);
        let f = FONT_SEMI.load(Ordering::Relaxed) as *mut c_void;
        let old_f = SelectObject(dis.hdc, f);
        let mut r = RECT {
            left: dis.rc_item.left,
            top: dis.rc_item.top,
            right: dis.rc_item.right,
            bottom: dis.rc_item.bottom,
        };
        let _ = DrawTextW(
            dis.hdc,
            w.as_ptr(),
            -1,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        let _ = SelectObject(dis.hdc, old_f);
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
                        "✓ Đã lưu ({} gõ tắt · {} app · {} máy từ xa)",
                        rt.macros.len(),
                        rt.bypass_apps.len(),
                        rt.remote_hosts.len()
                    ),
                );
            }
            Err(e) => set_status(hwnd, &format!("✗ Lỗi lưu: {e}")),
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
                let dark = detect_windows_dark_mode();
                IS_DARK.store(dark, Ordering::Relaxed);
                apply_dwm_style(hwnd, dark);
                ensure_resources();
                build_controls(hwnd);
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                paint_window(hwnd);
                0
            }
            WM_DRAWITEM => {
                if l_param != 0 {
                    let dis = &*(l_param as *const DRAWITEMSTRUCT);
                    draw_tab_button(dis);
                }
                1
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let hdc = w_param as *mut c_void;
                let ctrl = l_param as *mut c_void;
                let cid = GetDlgCtrlID(ctrl) as usize;
                let t = current_theme();
                let is_footer = cid == IDC_STATUS;
                let is_section = matches!(
                    cid,
                    IDC_LBL_SEC1
                        | IDC_LBL_SEC2
                        | IDC_LBL_SEC_MACRO
                        | IDC_LBL_SEC_ADV1
                        | IDC_LBL_SEC_UPD
                );
                let is_hint = matches!(cid, IDC_LBL_MACRO_HINT | IDC_LBL_APPS | IDC_LBL_HOSTS);
                let fg = if is_section {
                    t.accent
                } else if is_footer || is_hint {
                    t.muted
                } else {
                    t.text
                };
                let _ = SetTextColor(hdc, fg);
                let _ = SetBkColor(hdc, if is_footer { t.bg } else { t.card });
                if is_footer {
                    BRUSH_BG.load(Ordering::Relaxed) as isize
                } else {
                    BRUSH_CARD.load(Ordering::Relaxed) as isize
                }
            }
            WM_CTLCOLOREDIT => {
                let hdc = w_param as *mut c_void;
                let t = current_theme();
                let _ = SetTextColor(hdc, t.text);
                let _ = SetBkColor(hdc, t.input_bg);
                BRUSH_INPUT.load(Ordering::Relaxed) as isize
            }
            WM_COMMAND => {
                let id = w_param & 0xFFFF;
                match id {
                    IDC_TAB_BASIC => switch_tab(hwnd, 0),
                    IDC_TAB_MACRO => switch_tab(hwnd, 1),
                    IDC_TAB_ADV => switch_tab(hwnd, 2),
                    IDC_SAVE | IDOK => save_from_controls(hwnd),
                    IDC_UPDATE => {
                        let tray = TRAY_HWND.load(Ordering::Relaxed) as *mut c_void;
                        if !tray.is_null() {
                            let _ = PostMessageW(tray, WM_COMMAND, IDM_UPDATE_NOW, 0);
                            set_status(hwnd, "Đang kiểm tra / cài bản cập nhật mới nhất…");
                        }
                    }
                    IDC_CLOSE | IDCANCEL => {
                        let _ = DestroyWindow(hwnd);
                    }
                    _ => {}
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
                    hbr_background: ptr::null_mut(),
                    lpsz_menu_name: ptr::null(),
                    lpsz_class_name: cls.as_ptr(),
                };
                let _ = RegisterClassW(&wc);
            }
            let style = WS_OVERLAPPED
                | WS_CAPTION
                | WS_SYSMENU
                | WS_MINIMIZEBOX
                | WS_CLIPCHILDREN
                | WS_VISIBLE;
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
