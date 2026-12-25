// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Native Win32 Settings window for `EnVi.exe` synchronized 1:1 with macOS `PreferencesWindow.swift`:
//! - Sleek `612 x 534` Apple landscape layout: unified top header (Brand + live green status dot
//!   on the left, 4-tab floating capsule bar `Cơ bản | Gõ tắt | Ứng dụng | Hệ thống` on the right).
//! - Soft 15%-tint Apple pastel icon tiles, anti-aliased GDI+ rounded cards (`r = 13`), delicate
//!   `36x20` toggle switches, instant-apply on every change (zero clunky Save/Cancel footer).
//! - Rock-solid ClearType `Segoe UI`, automatic Windows 11 Light/Dark Mode + DWM rounded corners.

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
pub fn show_enabled(on: bool) {
    win32_ui::show_enabled(on);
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

    use envi_runtime::{
        format_macro_lines, load_config_with_backup, merge_macro_lines, parse_list_lines,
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
    const ES_MULTILINE: u32 = 0x0004;
    const ES_AUTOVSCROLL: u32 = 0x0040;
    const ES_WANTRETURN: u32 = 0x1000;
    const SS_NOPREFIX: u32 = 0x0080;
    const SS_CENTER: u32 = 0x0001;
    const BS_OWNERDRAW: u32 = 0x000B;

    const WM_CREATE: u32 = 0x0001;
    const WM_DESTROY: u32 = 0x0002;
    const WM_ACTIVATE: u32 = 0x0006;
    const EM_GETMODIFY: u32 = 0x00B8;
    const EM_SETMODIFY: u32 = 0x00B9;
    const WM_PAINT: u32 = 0x000F;
    const WM_CLOSE: u32 = 0x0010;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_SETCURSOR: u32 = 0x0020;
    const WM_SETFONT: u32 = 0x0030;
    const WM_DRAWITEM: u32 = 0x002B;
    const WM_COMMAND: u32 = 0x0111;
    const WM_CTLCOLOREDIT: u32 = 0x0133;
    const WM_CTLCOLORBTN: u32 = 0x0135;
    const WM_CTLCOLORSTATIC: u32 = 0x0138;
    const WM_MOUSEMOVE: u32 = 0x0200;

    const MF_STRING: u32 = 0x0000_0000;
    const MF_CHECKED: u32 = 0x0000_0008;
    const TPM_LEFTALIGN: u32 = 0x0000;
    const TPM_TOPALIGN: u32 = 0x0000;
    const TPM_RETURNCMD: u32 = 0x0100;
    const IDCANCEL: usize = 2;

    // Tray command IDs (must match `win32_tray.rs`)
    const IDM_ELEVATE: usize = 1007;
    const IDM_TOGGLE_ALL: usize = 1025;
    const IDM_RELOAD: usize = 1008;
    const IDM_CLIP_TCVN3: usize = 1010;
    const IDM_CLIP_TO_UNI: usize = 1011;
    const IDM_CLIP_VNI: usize = 1012;
    const IDM_UPDATE_NOW: usize = 1015;

    // 4 synchronized navigation tabs (matching macOS 1:1)
    const IDC_TAB_BASIC: usize = 1901;
    const IDC_TAB_MACRO: usize = 1902;
    const IDC_TAB_APPS: usize = 1903;
    const IDC_TAB_SYS: usize = 1904;

    // Segmented controls
    const IDC_M_TELEX: usize = 1910;
    const IDC_M_VNI: usize = 1911;
    const IDC_M_VIQR: usize = 1912;
    const IDC_RM_YIELD: usize = 1920;
    const IDC_RM_LOCAL: usize = 1921;

    // Toggle switches (instant-apply)
    const IDC_ENABLED: usize = 2001;
    const IDC_MODERN: usize = 2004;
    const IDC_SMART: usize = 2005;
    const IDC_AUTOCORR: usize = 2006;
    const IDC_MACRO_EN: usize = 2011;
    const IDC_W_UHORN: usize = 2016;
    const IDC_FIX_AUTO: usize = 2018;

    // Action & editor controls
    const IDC_HOTKEY_BTN: usize = 2003;
    const IDC_SAVE_MACRO: usize = 2008;
    const IDC_SAVE_APPS: usize = 2009;
    const IDC_TOAST: usize = 2010;
    const IDC_FOOTER: usize = 2012;
    const IDC_MACROS: usize = 2013;
    const IDC_APPS: usize = 2014;
    const IDC_HOSTS: usize = 2015;
    const IDC_UPDATE: usize = 2017;
    const IDC_ADMIN_BTN: usize = 2019;
    const IDC_CLIP_1: usize = 2020;
    const IDC_CLIP_2: usize = 2021;
    const IDC_CLIP_3: usize = 2022;

    // Labels
    const IDC_LBL_MACRO_HINT: usize = 2056;
    const IDC_LBL_APPS: usize = 2058;
    const IDC_LBL_HOSTS: usize = 2059;

    const TAB0_IDS: &[usize] = &[
        IDC_ENABLED,
        IDC_M_TELEX,
        IDC_M_VNI,
        IDC_M_VIQR,
        IDC_HOTKEY_BTN,
        IDC_MODERN,
        IDC_SMART,
        IDC_AUTOCORR,
        IDC_W_UHORN,
        IDC_FIX_AUTO,
        IDC_RM_YIELD,
        IDC_RM_LOCAL,
    ];
    const TAB1_IDS: &[usize] = &[IDC_MACRO_EN, IDC_LBL_MACRO_HINT, IDC_SAVE_MACRO, IDC_MACROS];
    const TAB2_IDS: &[usize] = &[
        IDC_LBL_APPS,
        IDC_SAVE_APPS,
        IDC_APPS,
        IDC_LBL_HOSTS,
        IDC_HOSTS,
    ];
    const TAB3_IDS: &[usize] = &[
        IDC_UPDATE,
        IDC_ADMIN_BTN,
        IDC_CLIP_1,
        IDC_CLIP_2,
        IDC_CLIP_3,
        IDC_TOAST,
    ];

    const HOTKEY_LABELS: [&str; 5] = [
        "Ctrl + Shift (Mặc định)",
        "Alt + Z",
        "Ctrl + Shift + Z",
        "Ctrl + Shift + E",
        "Ctrl + Alt + E",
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
    const DT_LEFT: u32 = 0x0000;
    const DT_CENTER: u32 = 0x0001;
    const DT_VCENTER: u32 = 0x0004;
    const DT_SINGLELINE: u32 = 0x0020;

    // Airy Apple macOS System Settings proportions (628 x 544 logical 96-DPI)
    const CLIENT_W: i32 = 628;
    const CLIENT_H: i32 = 544;

    static REGISTERED: AtomicBool = AtomicBool::new(false);
    static GDIP_INIT: AtomicBool = AtomicBool::new(false);
    pub(super) static SETTINGS_HWND: AtomicUsize = AtomicUsize::new(0);
    static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
    static ACTIVE_TAB: AtomicUsize = AtomicUsize::new(0);
    static HOVER_ID: AtomicUsize = AtomicUsize::new(0);
    static IS_DARK: AtomicBool = AtomicBool::new(false);

    static ST_ENABLED: AtomicBool = AtomicBool::new(true);
    static ST_MODERN: AtomicBool = AtomicBool::new(true);
    static ST_SMART: AtomicBool = AtomicBool::new(true);
    static ST_AUTOCORR: AtomicBool = AtomicBool::new(true);
    static ST_W_UHORN: AtomicBool = AtomicBool::new(true);
    static ST_FIX_AUTO: AtomicBool = AtomicBool::new(false);
    static ST_MACRO_EN: AtomicBool = AtomicBool::new(true);
    static ST_METHOD: AtomicUsize = AtomicUsize::new(0);
    static ST_HOTKEY: AtomicUsize = AtomicUsize::new(0);
    static ST_REMOTE: AtomicUsize = AtomicUsize::new(0);

    static FONT_BODY: AtomicUsize = AtomicUsize::new(0);
    static FONT_SEMI: AtomicUsize = AtomicUsize::new(0);
    static FONT_TITLE: AtomicUsize = AtomicUsize::new(0);
    static FONT_SUB: AtomicUsize = AtomicUsize::new(0);
    static FONT_MINI: AtomicUsize = AtomicUsize::new(0);
    static BRUSH_BG: AtomicUsize = AtomicUsize::new(0);
    static BRUSH_CARD: AtomicUsize = AtomicUsize::new(0);
    static BRUSH_INPUT: AtomicUsize = AtomicUsize::new(0);

    const fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    fn rgb_to_argb(c: u32, alpha: u8) -> u32 {
        let r = (c & 0xFF) as u8;
        let g = ((c >> 8) & 0xFF) as u8;
        let b = ((c >> 16) & 0xFF) as u8;
        ((alpha as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
    }

    struct Theme {
        bg: u32,
        card: u32,
        row_hover: u32,
        border: u32,
        divider: u32,
        input_bg: u32,
        text: u32,
        muted: u32,
        accent: u32,
        accent_hover: u32,
        accent_press: u32,
        green: u32,
        badge_red: u32,
        seg_track: u32,
        seg_active: u32,
        seg_active_border: u32,
        toggle_off: u32,
        knob: u32,
        tile_alpha: u8,
        shadow_alpha: u8,
    }

    fn current_theme() -> Theme {
        if IS_DARK.load(Ordering::Relaxed) {
            Theme {
                bg: rgb(0x1C, 0x1C, 0x1E),
                card: rgb(0x26, 0x26, 0x2A),
                row_hover: rgb(0x2F, 0x2F, 0x35),
                border: rgb(0x3A, 0x3A, 0x42),
                divider: rgb(0x33, 0x33, 0x3A),
                input_bg: rgb(0x1E, 0x1E, 0x22),
                text: rgb(0xF5, 0xF5, 0xF7),
                muted: rgb(0x9A, 0x9F, 0xAA),
                accent: rgb(0x0A, 0x84, 0xFF),
                accent_hover: rgb(0x2E, 0x96, 0xFF),
                accent_press: rgb(0x00, 0x6E, 0xDE),
                green: rgb(0x30, 0xD1, 0x58),
                badge_red: rgb(0xE8, 0x3E, 0x3A),
                seg_track: rgb(0x2B, 0x2B, 0x31),
                seg_active: rgb(0x43, 0x43, 0x4B),
                seg_active_border: rgb(0x56, 0x56, 0x60),
                toggle_off: rgb(0x46, 0x46, 0x4D),
                knob: rgb(0xFF, 0xFF, 0xFF),
                tile_alpha: 54,
                shadow_alpha: 65,
            }
        } else {
            Theme {
                bg: rgb(0xF5, 0xF5, 0xF7),
                card: rgb(0xFF, 0xFF, 0xFF),
                row_hover: rgb(0xF7, 0xF8, 0xFB),
                border: rgb(0xE2, 0xE5, 0xED),
                divider: rgb(0xEE, 0xF0, 0xF5),
                input_bg: rgb(0xF8, 0xF9, 0xFB),
                text: rgb(0x1D, 0x1D, 0x1F),
                muted: rgb(0x6E, 0x73, 0x7F),
                accent: rgb(0x00, 0x71, 0xE3),
                accent_hover: rgb(0x00, 0x7C, 0xF5),
                accent_press: rgb(0x00, 0x5B, 0xB5),
                green: rgb(0x28, 0xA7, 0x45),
                badge_red: rgb(0xE5, 0x39, 0x35),
                seg_track: rgb(0xE8, 0xEA, 0xF0),
                seg_active: rgb(0xFF, 0xFF, 0xFF),
                seg_active_border: rgb(0xD5, 0xDA, 0xE3),
                toggle_off: rgb(0xCC, 0xD1, 0xDA),
                knob: rgb(0xFF, 0xFF, 0xFF),
                tile_alpha: 34,
                shadow_alpha: 16,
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

    #[repr(C)]
    struct GdiplusStartupInput {
        gdiplus_version: u32,
        debug_event_callback: *const c_void,
        suppress_background_thread: i32,
        suppress_external_codecs: i32,
    }

    #[link(name = "gdiplus")]
    extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut c_void,
        ) -> i32;
        fn GdipCreateFromHDC(hdc: *mut c_void, graphics: *mut *mut c_void) -> i32;
        fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
        fn GdipSetSmoothingMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32;
        fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
        fn GdipDeleteBrush(brush: *mut c_void) -> i32;
        fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
        fn GdipDeletePen(pen: *mut c_void) -> i32;
        fn GdipCreatePath(brush_mode: i32, path: *mut *mut c_void) -> i32;
        fn GdipDeletePath(path: *mut c_void) -> i32;
        fn GdipAddPathArc(
            path: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
            start_angle: f32,
            sweep_angle: f32,
        ) -> i32;
        fn GdipClosePathFigure(path: *mut c_void) -> i32;
        fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
        fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
        fn GdipFillEllipse(
            graphics: *mut c_void,
            brush: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
        ) -> i32;
        fn GdipDrawLine(
            graphics: *mut c_void,
            pen: *mut c_void,
            x1: f32,
            y1: f32,
            x2: f32,
            y2: f32,
        ) -> i32;
        fn GdipDrawArc(
            graphics: *mut c_void,
            pen: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
            start_angle: f32,
            sweep_angle: f32,
        ) -> i32;
        fn GdipDrawEllipse(
            graphics: *mut c_void,
            pen: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
        ) -> i32;
        fn GdipDrawRectangle(
            graphics: *mut c_void,
            pen: *mut c_void,
            x: f32,
            y: f32,
            width: f32,
            height: f32,
        ) -> i32;
    }

    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
        fn LoadLibraryExW(
            lp_lib_file_name: *const u16,
            h_file: *mut c_void,
            dw_flags: u32,
        ) -> *mut c_void;
        fn FreeLibrary(h_lib_module: *mut c_void) -> i32;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const u8) -> *const c_void;
        fn GetCurrentProcess() -> *mut c_void;
        fn SetProcessWorkingSetSize(
            h_process: *mut c_void,
            dw_minimum_working_set_size: usize,
            dw_maximum_working_set_size: usize,
        ) -> i32;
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
        fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
        fn DeleteObject(ho: *mut c_void) -> i32;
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
        fn GetWindowRect(h_wnd: *mut c_void, lp_rect: *mut RECT) -> i32;
        fn ShowWindow(h_wnd: *mut c_void, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(h_wnd: *mut c_void) -> i32;
        fn DestroyWindow(h_wnd: *mut c_void) -> i32;
        fn IsWindow(h_wnd: *mut c_void) -> i32;
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn LoadCursorW(h_inst: *mut c_void, lp_cursor_name: *const u16) -> *mut c_void;
        fn SetCursor(h_cursor: *mut c_void) -> *mut c_void;
        fn GetDC(h_wnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(h_wnd: *mut c_void, hdc: *mut c_void) -> i32;
        fn AdjustWindowRectEx(rect: *mut RECT, style: u32, menu: i32, ex_style: u32) -> i32;
        fn BeginPaint(h_wnd: *mut c_void, lp_paint: *mut PAINTSTRUCT) -> *mut c_void;
        fn EndPaint(h_wnd: *mut c_void, lp_paint: *const PAINTSTRUCT) -> i32;
        fn FillRect(hdc: *mut c_void, lprc: *const RECT, hbr: *mut c_void) -> i32;
        fn GetClientRect(h_wnd: *mut c_void, lp_rect: *mut RECT) -> i32;
        fn InvalidateRect(h_wnd: *mut c_void, lp_rect: *const RECT, b_erase: i32) -> i32;
        fn CreatePopupMenu() -> *mut c_void;
        fn AppendMenuW(
            h_menu: *mut c_void,
            u_flags: u32,
            u_id: usize,
            lp_new_item: *const u16,
        ) -> i32;
        fn TrackPopupMenu(
            h_menu: *mut c_void,
            u_flags: u32,
            x: i32,
            y: i32,
            n_reserved: i32,
            h_wnd: *mut c_void,
            prc_rect: *const c_void,
        ) -> i32;
        fn DestroyMenu(h_menu: *mut c_void) -> i32;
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

    unsafe fn ensure_gdiplus() {
        if !GDIP_INIT.swap(true, Ordering::Relaxed) {
            let mut token: usize = 0;
            let input = GdiplusStartupInput {
                gdiplus_version: 1,
                debug_event_callback: ptr::null(),
                suppress_background_thread: 0,
                suppress_external_codecs: 0,
            };
            let _ = GdiplusStartup(&mut token, &input, ptr::null_mut());
        }
    }

    /// Anti-aliased rounded rectangle via GDI+ with alpha support for Apple-style pastel tiles.
    unsafe fn aa_round_rect_alpha(
        hdc: *mut c_void,
        rect: (i32, i32, i32, i32),
        radius: f32,
        fill_rgb: u32,
        fill_alpha: u8,
        border_rgb: Option<u32>,
    ) {
        let mut g: *mut c_void = ptr::null_mut();
        if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
            return;
        }
        let _ = GdipSetSmoothingMode(g, 4);
        let _ = GdipSetPixelOffsetMode(g, 2);

        let (ix, iy, iw, ih) = rect;
        let x = ix as f32 + 0.5;
        let y = iy as f32 + 0.5;
        let w = (iw as f32 - 1.0).max(1.0);
        let h = (ih as f32 - 1.0).max(1.0);
        let d = (radius * 2.0).min(w).min(h).max(1.0);

        let mut path: *mut c_void = ptr::null_mut();
        if GdipCreatePath(0, &mut path) == 0 && !path.is_null() {
            let _ = GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            let _ = GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            let _ = GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            let _ = GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            let _ = GdipClosePathFigure(path);

            let mut br: *mut c_void = ptr::null_mut();
            if GdipCreateSolidFill(rgb_to_argb(fill_rgb, fill_alpha), &mut br) == 0 && !br.is_null()
            {
                let _ = GdipFillPath(g, br, path);
                let _ = GdipDeleteBrush(br);
            }
            if let Some(b_col) = border_rgb {
                let mut pen: *mut c_void = ptr::null_mut();
                if GdipCreatePen1(rgb_to_argb(b_col, 255), 1.0, 2, &mut pen) == 0 && !pen.is_null()
                {
                    let _ = GdipDrawPath(g, pen, path);
                    let _ = GdipDeletePen(pen);
                }
            }
            let _ = GdipDeletePath(path);
        }
        let _ = GdipDeleteGraphics(g);
    }

    unsafe fn aa_round_rect(
        hdc: *mut c_void,
        rect: (i32, i32, i32, i32),
        radius: f32,
        fill_rgb: u32,
        border_rgb: Option<u32>,
    ) {
        aa_round_rect_alpha(hdc, rect, radius, fill_rgb, 255, border_rgb);
    }

    unsafe fn aa_circle_alpha(hdc: *mut c_void, x: f32, y: f32, d: f32, fill_rgb: u32, alpha: u8) {
        let mut g: *mut c_void = ptr::null_mut();
        if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
            return;
        }
        let _ = GdipSetSmoothingMode(g, 4);
        let _ = GdipSetPixelOffsetMode(g, 2);
        let mut br: *mut c_void = ptr::null_mut();
        if GdipCreateSolidFill(rgb_to_argb(fill_rgb, alpha), &mut br) == 0 && !br.is_null() {
            let _ = GdipFillEllipse(g, br, x, y, d, d);
            let _ = GdipDeleteBrush(br);
        }
        let _ = GdipDeleteGraphics(g);
    }

    unsafe fn aa_circle(hdc: *mut c_void, x: f32, y: f32, d: f32, fill_rgb: u32) {
        aa_circle_alpha(hdc, x, y, d, fill_rgb, 255);
    }

    /// Elevated Apple card with soft 1px drop-shadow underneath.
    unsafe fn draw_card(hdc: *mut c_void, rect: (i32, i32, i32, i32)) {
        let t = current_theme();
        let (x, y, w, h) = rect;
        aa_round_rect_alpha(
            hdc,
            (x, y + sc(2), w, h),
            scf(13.0),
            rgb(0, 0, 0),
            t.shadow_alpha,
            None,
        );
        aa_round_rect(hdc, (x, y, w, h), scf(13.0), t.card, Some(t.border));
    }

    #[derive(Clone, Copy)]
    enum IconKind {
        Power,
        Keyboard,
        Shortcut,
        ToneChar,
        Sparkle,
        Check,
        UHornChar,
        Globe,
        Monitor,
        MacroLines,
        Refresh,
        Shield,
        HalfMoon,
        Clipboard,
    }

    /// Crisp anti-aliased GDI+ vector icon inside a 15%-tint Apple pastel squircle (SF Symbols parity).
    unsafe fn draw_vector_tile(hdc: *mut c_void, x: i32, y: i32, kind: IconKind, tint: u32) {
        let t = current_theme();
        let s = sc(26);
        aa_round_rect_alpha(hdc, (x, y, s, s), scf(7.5), tint, t.tile_alpha, None);

        if let Some(ch) = match kind {
            IconKind::ToneChar => Some("ă"),
            IconKind::UHornChar => Some("ư"),
            _ => None,
        } {
            let f = FONT_SEMI.load(Ordering::Relaxed) as *mut c_void;
            let old = SelectObject(hdc, f);
            let _ = SetBkMode(hdc, TRANSPARENT);
            let _ = SetTextColor(hdc, tint);
            let mut rc = RECT {
                left: x,
                top: y - sc(1),
                right: x + s,
                bottom: y + s,
            };
            let w = to_wide(ch);
            let _ = DrawTextW(
                hdc,
                w.as_ptr(),
                -1,
                &mut rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let _ = SelectObject(hdc, old);
            return;
        }

        let mut g: *mut c_void = ptr::null_mut();
        if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
            return;
        }
        let _ = GdipSetSmoothingMode(g, 4);
        let _ = GdipSetPixelOffsetMode(g, 2);
        let mut pen: *mut c_void = ptr::null_mut();
        let stroke = scf(1.65);
        if GdipCreatePen1(rgb_to_argb(tint, 255), stroke, 2, &mut pen) != 0 || pen.is_null() {
            let _ = GdipDeleteGraphics(g);
            return;
        }
        let cx = x as f32 + (s as f32) * 0.5;
        let cy = y as f32 + (s as f32) * 0.5;
        let u = scf(1.0);

        match kind {
            IconKind::Power => {
                let _ = GdipDrawArc(
                    g,
                    pen,
                    cx - 5.2 * u,
                    cy - 4.8 * u,
                    10.4 * u,
                    10.4 * u,
                    -55.0,
                    290.0,
                );
                let _ = GdipDrawLine(g, pen, cx, cy - 6.2 * u, cx, cy - 0.6 * u);
            }
            IconKind::Keyboard => {
                let _ = GdipDrawRectangle(g, pen, cx - 6.5 * u, cy - 4.2 * u, 13.0 * u, 8.4 * u);
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 3.6 * u,
                    cy - 1.2 * u,
                    cx - 1.8 * u,
                    cy - 1.2 * u,
                );
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx + 1.8 * u,
                    cy - 1.2 * u,
                    cx + 3.6 * u,
                    cy - 1.2 * u,
                );
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 3.0 * u,
                    cy + 1.8 * u,
                    cx + 3.0 * u,
                    cy + 1.8 * u,
                );
            }
            IconKind::Shortcut => {
                let _ = GdipDrawRectangle(g, pen, cx - 5.5 * u, cy - 5.5 * u, 11.0 * u, 11.0 * u);
                let _ = GdipDrawLine(g, pen, cx - 2.6 * u, cy, cx + 2.6 * u, cy);
                let _ = GdipDrawLine(g, pen, cx, cy - 2.6 * u, cx, cy + 2.6 * u);
            }
            IconKind::Sparkle => {
                let _ = GdipDrawLine(g, pen, cx, cy - 6.0 * u, cx, cy + 6.0 * u);
                let _ = GdipDrawLine(g, pen, cx - 6.0 * u, cy, cx + 6.0 * u, cy);
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 3.4 * u,
                    cy - 3.4 * u,
                    cx + 3.4 * u,
                    cy + 3.4 * u,
                );
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx + 3.4 * u,
                    cy - 3.4 * u,
                    cx - 3.4 * u,
                    cy + 3.4 * u,
                );
            }
            IconKind::Check => {
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 5.0 * u,
                    cy + 0.4 * u,
                    cx - 1.4 * u,
                    cy + 4.0 * u,
                );
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 1.4 * u,
                    cy + 4.0 * u,
                    cx + 5.4 * u,
                    cy - 3.8 * u,
                );
            }
            IconKind::Globe => {
                let _ = GdipDrawEllipse(g, pen, cx - 5.6 * u, cy - 5.6 * u, 11.2 * u, 11.2 * u);
                let _ = GdipDrawEllipse(g, pen, cx - 2.6 * u, cy - 5.6 * u, 5.2 * u, 11.2 * u);
                let _ = GdipDrawLine(g, pen, cx - 5.4 * u, cy, cx + 5.4 * u, cy);
            }
            IconKind::Monitor => {
                let _ = GdipDrawRectangle(g, pen, cx - 6.2 * u, cy - 5.0 * u, 12.4 * u, 7.8 * u);
                let _ = GdipDrawLine(g, pen, cx, cy + 2.8 * u, cx, cy + 5.4 * u);
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 3.4 * u,
                    cy + 5.4 * u,
                    cx + 3.4 * u,
                    cy + 5.4 * u,
                );
            }
            IconKind::MacroLines => {
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 5.5 * u,
                    cy - 3.6 * u,
                    cx + 5.5 * u,
                    cy - 3.6 * u,
                );
                let _ = GdipDrawLine(g, pen, cx - 5.5 * u, cy, cx + 5.5 * u, cy);
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 5.5 * u,
                    cy + 3.6 * u,
                    cx + 2.0 * u,
                    cy + 3.6 * u,
                );
            }
            IconKind::Refresh => {
                let _ = GdipDrawArc(
                    g,
                    pen,
                    cx - 5.2 * u,
                    cy - 5.2 * u,
                    10.4 * u,
                    10.4 * u,
                    -40.0,
                    285.0,
                );
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx + 2.0 * u,
                    cy - 5.4 * u,
                    cx + 5.2 * u,
                    cy - 3.2 * u,
                );
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx + 5.2 * u,
                    cy - 3.2 * u,
                    cx + 1.8 * u,
                    cy - 1.2 * u,
                );
            }
            IconKind::Shield => {
                let _ = GdipDrawLine(g, pen, cx, cy - 6.0 * u, cx + 5.0 * u, cy - 3.8 * u);
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx + 5.0 * u,
                    cy - 3.8 * u,
                    cx + 4.2 * u,
                    cy + 1.8 * u,
                );
                let _ = GdipDrawLine(g, pen, cx + 4.2 * u, cy + 1.8 * u, cx, cy + 5.8 * u);
                let _ = GdipDrawLine(g, pen, cx, cy + 5.8 * u, cx - 4.2 * u, cy + 1.8 * u);
                let _ = GdipDrawLine(
                    g,
                    pen,
                    cx - 4.2 * u,
                    cy + 1.8 * u,
                    cx - 5.0 * u,
                    cy - 3.8 * u,
                );
                let _ = GdipDrawLine(g, pen, cx - 5.0 * u, cy - 3.8 * u, cx, cy - 6.0 * u);
            }
            IconKind::HalfMoon => {
                let _ = GdipDrawEllipse(g, pen, cx - 5.4 * u, cy - 5.4 * u, 10.8 * u, 10.8 * u);
                let _ = GdipDrawLine(g, pen, cx, cy - 5.4 * u, cx, cy + 5.4 * u);
            }
            IconKind::Clipboard => {
                let _ = GdipDrawRectangle(g, pen, cx - 4.8 * u, cy - 4.2 * u, 9.6 * u, 9.6 * u);
                let _ = GdipDrawRectangle(g, pen, cx - 2.4 * u, cy - 5.8 * u, 4.8 * u, 2.4 * u);
            }
            IconKind::ToneChar | IconKind::UHornChar => {}
        }
        let _ = GdipDeletePen(pen);
        let _ = GdipDeleteGraphics(g);
    }

    unsafe fn aa_chevron_down(hdc: *mut c_void, cx: f32, cy: f32, half: f32, color_rgb: u32) {
        let mut g: *mut c_void = ptr::null_mut();
        if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
            return;
        }
        let _ = GdipSetSmoothingMode(g, 4);
        let _ = GdipSetPixelOffsetMode(g, 2);
        let mut pen: *mut c_void = ptr::null_mut();
        if GdipCreatePen1(rgb_to_argb(color_rgb, 255), scf(1.4), 2, &mut pen) == 0 && !pen.is_null()
        {
            let _ = GdipDrawLine(g, pen, cx - half, cy - half * 0.45, cx, cy + half * 0.55);
            let _ = GdipDrawLine(g, pen, cx, cy + half * 0.55, cx + half, cy - half * 0.45);
            let _ = GdipDeletePen(pen);
        }
        let _ = GdipDeleteGraphics(g);
    }

    unsafe fn draw_row_text(
        hdc: *mut c_void,
        x: i32,
        top: i32,
        right: i32,
        title: &str,
        subtitle: Option<&str>,
    ) {
        let t = current_theme();
        let body_f = FONT_BODY.load(Ordering::Relaxed) as *mut c_void;
        let sub_f = FONT_SUB.load(Ordering::Relaxed) as *mut c_void;
        let _ = SetBkMode(hdc, TRANSPARENT);
        let old = SelectObject(hdc, body_f);
        let _ = SetTextColor(hdc, t.text);
        if let Some(sub) = subtitle {
            let mut tr = RECT {
                left: x,
                top: top + sc(6),
                right,
                bottom: top + sc(23),
            };
            let tw = to_wide(title);
            let _ = DrawTextW(hdc, tw.as_ptr(), -1, &mut tr, DT_LEFT | DT_SINGLELINE);
            let _ = SelectObject(hdc, sub_f);
            let _ = SetTextColor(hdc, t.muted);
            let mut sr = RECT {
                left: x,
                top: top + sc(24),
                right,
                bottom: top + sc(41),
            };
            let sw = to_wide(sub);
            let _ = DrawTextW(hdc, sw.as_ptr(), -1, &mut sr, DT_LEFT | DT_SINGLELINE);
        } else {
            let mut tr = RECT {
                left: x,
                top,
                right,
                bottom: top + sc(42),
            };
            let tw = to_wide(title);
            let _ = DrawTextW(
                hdc,
                tw.as_ptr(),
                -1,
                &mut tr,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        }
        let _ = SelectObject(hdc, old);
    }

    fn detect_windows_dark_mode() -> bool {
        const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
        const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
        let sub = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let val = to_wide("AppsUseLightTheme");
        let mut data: u32 = 1;
        let mut size: u32 = 4;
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

    unsafe fn apply_dwm_style(hwnd: *mut c_void, dark: bool) {
        let dll = to_wide("dwmapi.dll");
        let h = LoadLibraryExW(dll.as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() {
            return;
        }
        let p = GetProcAddress(h, b"DwmSetWindowAttribute\0".as_ptr());
        if !p.is_null() {
            let f = std::mem::transmute::<
                *const c_void,
                unsafe extern "system" fn(*mut c_void, u32, *const c_void, u32) -> i32,
            >(p);
            let dark_val: i32 = i32::from(dark);
            let _ = f(hwnd, 20, (&dark_val as *const i32).cast::<c_void>(), 4);
            let corner_round: u32 = 2;
            let _ = f(hwnd, 33, (&corner_round as *const u32).cast::<c_void>(), 4);
        }
        let _ = FreeLibrary(h);
    }

    unsafe fn apply_control_theme(ctrl: *mut c_void, dark: bool) {
        if ctrl.is_null() {
            return;
        }
        let dll = to_wide("uxtheme.dll");
        let h = LoadLibraryExW(dll.as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() {
            return;
        }
        let p = GetProcAddress(h, b"SetWindowTheme\0".as_ptr());
        if !p.is_null() {
            let f = std::mem::transmute::<
                *const c_void,
                unsafe extern "system" fn(*mut c_void, *const u16, *const u16) -> i32,
            >(p);
            let name = to_wide(if dark {
                "DarkMode_Explorer"
            } else {
                "Explorer"
            });
            let _ = f(ctrl, name.as_ptr(), ptr::null());
        }
        let _ = FreeLibrary(h);
    }

    fn system_dpi() -> i32 {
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

    fn scf(v: f32) -> f32 {
        v * (system_dpi() as f32) / 96.0
    }

    unsafe fn make_font(px: i32, weight: i32) -> *mut c_void {
        let face = to_wide("Segoe UI");
        CreateFontW(
            -sc(px),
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
        ensure_gdiplus();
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
            FONT_TITLE.store(make_font(17, FW_BOLD) as usize, Ordering::Relaxed);
            FONT_SUB.store(make_font(12, FW_NORMAL) as usize, Ordering::Relaxed);
            FONT_MINI.store(make_font(11, FW_NORMAL) as usize, Ordering::Relaxed);
        }
    }

    struct Ctl<'a> {
        cls: &'a str,
        text: &'a str,
        style: u32,
        rect: (i32, i32, i32, i32),
        id: usize,
        font: *mut c_void,
    }

    unsafe fn add(parent: *mut c_void, c: &Ctl<'_>) -> *mut c_void {
        let w_cls = to_wide(c.cls);
        let w_txt = to_wide(c.text);
        let (x, y, w, h) = c.rect;
        let hwnd = CreateWindowExW(
            0,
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

    unsafe fn toggle_row(parent: *mut c_void, y: i32, h: i32, id: usize) {
        let font = FONT_BODY.load(Ordering::Relaxed) as *mut c_void;
        let label = toggle_meta(id).map_or("", |(_, title, _, _)| title);
        let _ = add(
            parent,
            &Ctl {
                cls: "BUTTON",
                text: label,
                style: BS_OWNERDRAW | WS_TABSTOP,
                rect: (26, y, 576, h),
                id,
                font,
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

    unsafe fn set_toast(hwnd: *mut c_void, text: &str) {
        let h = GetDlgItem(hwnd, IDC_TOAST as i32);
        if !h.is_null() {
            let w = to_wide(text);
            let _ = SetWindowTextW(h, w.as_ptr());
        }
    }

    unsafe fn switch_tab(hwnd: *mut c_void, tab: usize) {
        ACTIVE_TAB.store(tab, Ordering::Relaxed);
        for (idx, ids) in [TAB0_IDS, TAB1_IDS, TAB2_IDS, TAB3_IDS].iter().enumerate() {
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

    fn toggle_meta(id: usize) -> Option<(&'static AtomicBool, &'static str, &'static str, bool)> {
        match id {
            IDC_ENABLED => Some((
                &ST_ENABLED,
                "Bật gõ tiếng Việt",
                "Áp dụng cho mọi ứng dụng. Phím chuyển chỉ đổi ứng dụng đang gõ",
                true,
            )),
            IDC_MODERN => Some((
                &ST_MODERN,
                "Đặt dấu kiểu mới",
                "Bật: hoà, khoẻ, thuý · Tắt: hòa, khỏe, thúy",
                true,
            )),
            IDC_SMART => Some((
                &ST_SMART,
                "Smart Restore thông minh",
                "Tự giữ nguyên 176.634 từ tiếng Anh, mã nguồn, URL",
                true,
            )),
            IDC_AUTOCORR => Some((
                &ST_AUTOCORR,
                "Tự động sửa lỗi chính tả",
                "Bảo vệ 21.627 âm tiết Việt · Sửa đảo phím & g/gh",
                true,
            )),
            IDC_W_UHORN => Some((
                &ST_W_UHORN,
                "Gõ W đứng riêng ra chữ ư",
                "Bật: gõ w hoặc tw ra ư/tư · Tắt: chỉ dùng uw",
                true,
            )),
            IDC_FIX_AUTO => Some((
                &ST_FIX_AUTO,
                "Sửa lỗi gợi ý trình duyệt",
                "Tránh mất dấu trên thanh địa chỉ Chrome, Edge",
                true,
            )),
            IDC_MACRO_EN => Some((
                &ST_MACRO_EN,
                "Bật gõ tắt (Macro)",
                "Tự mở rộng từ viết tắt khi kết thúc bằng Space",
                false,
            )),
            _ => None,
        }
    }

    fn toggle_badge(id: usize) -> (IconKind, u32) {
        match id {
            IDC_ENABLED => (IconKind::Power, rgb(0x28, 0xA7, 0x45)),
            IDC_MODERN => (IconKind::ToneChar, rgb(0x0D, 0x94, 0x88)),
            IDC_SMART => (IconKind::Sparkle, rgb(0xEA, 0x58, 0x0C)),
            IDC_AUTOCORR => (IconKind::Check, rgb(0x00, 0x71, 0xE3)),
            IDC_W_UHORN => (IconKind::UHornChar, rgb(0x08, 0x91, 0xB2)),
            IDC_FIX_AUTO => (IconKind::Globe, rgb(0x16, 0xA3, 0x4A)),
            IDC_MACRO_EN => (IconKind::MacroLines, rgb(0x63, 0x66, 0xF1)),
            _ => (IconKind::Check, rgb(0x6B, 0x72, 0x80)),
        }
    }

    /// Instant atomic save + hot-reload (matching macOS live Settings behavior).
    unsafe fn save_now(hwnd: *mut c_void) {
        let Some(path) = config_path() else {
            return;
        };
        let mut rt = load_config_with_backup(&path);
        rt.engine.method = match ST_METHOD.load(Ordering::Relaxed) {
            1 => InputMethod::Vni,
            2 => InputMethod::Viqr,
            _ => InputMethod::Telex,
        };
        rt.toggle_hotkey = match ST_HOTKEY.load(Ordering::Relaxed) {
            1 => ToggleHotkey::AltZ,
            2 => ToggleHotkey::CtrlShiftZ,
            3 => ToggleHotkey::CtrlShiftE,
            4 => ToggleHotkey::CtrlAltE,
            _ => ToggleHotkey::CtrlShift,
        };
        rt.engine.tone_placement = if ST_MODERN.load(Ordering::Relaxed) {
            TonePlacement::Modern
        } else {
            TonePlacement::Classic
        };
        rt.engine.smart_restore = ST_SMART.load(Ordering::Relaxed);
        rt.engine.auto_correct = ST_AUTOCORR.load(Ordering::Relaxed);
        rt.macro_enabled = ST_MACRO_EN.load(Ordering::Relaxed);
        rt.auto_update = true;
        rt.engine.w_standalone_u_horn = ST_W_UHORN.load(Ordering::Relaxed);
        rt.fix_autocomplete = ST_FIX_AUTO.load(Ordering::Relaxed);
        rt.engine.remote_policy = if ST_REMOTE.load(Ordering::Relaxed) == 1 {
            RemoteCommitPolicy::LocalSafeCommit
        } else {
            RemoteCommitPolicy::PassThroughToRemote
        };
        // Chỉ ghi ô chữ đã sửa, để không xóa mục nơi khác vừa thêm.
        if text_modified(hwnd, IDC_MACROS) {
            rt.macros = merge_macro_lines(&read_text(hwnd, IDC_MACROS), &rt.macros);
        }
        if text_modified(hwnd, IDC_APPS) {
            rt.bypass_apps = parse_list_lines(&read_text(hwnd, IDC_APPS));
        }
        if text_modified(hwnd, IDC_HOSTS) {
            rt.remote_hosts = parse_list_lines(&read_text(hwnd, IDC_HOSTS));
        }

        if save_config_atomic(&path, &rt).is_ok() {
            for id in [IDC_MACROS, IDC_APPS, IDC_HOSTS] {
                let h = GetDlgItem(hwnd, id as i32);
                if !h.is_null() {
                    let _ = SendMessageW(h, EM_SETMODIFY, 0, 0);
                }
            }
            let tray = TRAY_HWND.load(Ordering::Relaxed) as *mut c_void;
            if !tray.is_null() {
                let _ = PostMessageW(tray, WM_COMMAND, IDM_RELOAD, 0);
            }
        }
    }

    unsafe fn open_hotkey_menu(hwnd: *mut c_void) {
        let btn = GetDlgItem(hwnd, IDC_HOTKEY_BTN as i32);
        if btn.is_null() {
            return;
        }
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let _ = GetWindowRect(btn, &mut rc);
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let cur = ST_HOTKEY.load(Ordering::Relaxed);
        for (i, label) in HOTKEY_LABELS.iter().enumerate() {
            let w = to_wide(label);
            let flags = MF_STRING | if i == cur { MF_CHECKED } else { 0 };
            let _ = AppendMenuW(menu, flags, i + 1, w.as_ptr());
        }
        let chosen = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            rc.left,
            rc.bottom + sc(2),
            0,
            hwnd,
            ptr::null(),
        );
        let _ = DestroyMenu(menu);
        if (1..=5).contains(&chosen) {
            ST_HOTKEY.store((chosen - 1) as usize, Ordering::Relaxed);
            let _ = InvalidateRect(btn, ptr::null(), 0);
            save_now(hwnd);
        }
    }

    fn load_states(rt: &envi_runtime::EnViRuntimeConfig) {
        ST_MODERN.store(
            rt.engine.tone_placement == TonePlacement::Modern,
            Ordering::Relaxed,
        );
        ST_SMART.store(rt.engine.smart_restore, Ordering::Relaxed);
        ST_AUTOCORR.store(rt.engine.auto_correct, Ordering::Relaxed);
        ST_W_UHORN.store(rt.engine.w_standalone_u_horn, Ordering::Relaxed);
        ST_FIX_AUTO.store(rt.fix_autocomplete, Ordering::Relaxed);
        ST_MACRO_EN.store(rt.macro_enabled, Ordering::Relaxed);
        ST_METHOD.store(
            match rt.engine.method {
                InputMethod::Vni => 1,
                InputMethod::Viqr => 2,
                _ => 0,
            },
            Ordering::Relaxed,
        );
        ST_HOTKEY.store(
            match rt.toggle_hotkey {
                ToggleHotkey::CtrlShift => 0,
                ToggleHotkey::AltZ => 1,
                ToggleHotkey::CtrlShiftZ => 2,
                ToggleHotkey::CtrlShiftE => 3,
                ToggleHotkey::CtrlAltE => 4,
            },
            Ordering::Relaxed,
        );
        ST_REMOTE.store(
            match rt.engine.remote_policy {
                RemoteCommitPolicy::LocalSafeCommit => 1,
                RemoteCommitPolicy::PassThroughToRemote => 0,
            },
            Ordering::Relaxed,
        );
    }

    /// Menu khay cũng sửa cấu hình: quay lại cửa sổ này thì đọc lại, không ghi đè bằng giá trị cũ.
    unsafe fn refresh_states(hwnd: *mut c_void) {
        if let Some(path) = config_path() {
            load_states(&load_config_with_backup(&path));
        }
        for &id in [TAB0_IDS, TAB1_IDS, TAB2_IDS, TAB3_IDS]
            .iter()
            .copied()
            .flatten()
        {
            let h = GetDlgItem(hwnd, id as i32);
            if !h.is_null() {
                let _ = InvalidateRect(h, ptr::null(), 0);
            }
        }
    }

    /// Trạng thái thật nằm ở khay; công tắc chỉ hiển thị lại.
    pub(super) fn show_enabled(on: bool) {
        ST_ENABLED.store(on, Ordering::Relaxed);
        let hwnd = SETTINGS_HWND.load(Ordering::Relaxed) as *mut c_void;
        if !hwnd.is_null() {
            // SAFETY: hwnd do cửa sổ này tạo, được xóa về 0 ở WM_DESTROY.
            unsafe {
                let h = GetDlgItem(hwnd, IDC_ENABLED as i32);
                if !h.is_null() {
                    let _ = InvalidateRect(h, ptr::null(), 0);
                }
            }
        }
    }

    /// Ô chữ người dùng đã sửa mà chưa lưu.
    unsafe fn text_modified(hwnd: *mut c_void, id: usize) -> bool {
        let h = GetDlgItem(hwnd, id as i32);
        !h.is_null() && SendMessageW(h, EM_GETMODIFY, 0, 0) != 0
    }

    unsafe fn save_edited_text(hwnd: *mut c_void) {
        if [IDC_MACROS, IDC_APPS, IDC_HOSTS]
            .iter()
            .any(|&id| text_modified(hwnd, id))
        {
            save_now(hwnd);
        }
    }

    unsafe fn build_controls(hwnd: *mut c_void) {
        let body = FONT_BODY.load(Ordering::Relaxed) as *mut c_void;
        let semi = FONT_SEMI.load(Ordering::Relaxed) as *mut c_void;
        let sub = FONT_SUB.load(Ordering::Relaxed) as *mut c_void;
        let mini = FONT_MINI.load(Ordering::Relaxed) as *mut c_void;
        let dark = IS_DARK.load(Ordering::Relaxed);

        let rt = config_path()
            .map(|p| load_config_with_backup(&p))
            .unwrap_or_default();
        load_states(&rt);

        // Top-right Floating Capsule Tab Bar (4 synchronized tabs inside x=272..608, y=14..48)
        for (id, label, x, w) in [
            (IDC_TAB_BASIC, "Cơ bản", 275, 78),
            (IDC_TAB_MACRO, "Gõ tắt", 355, 76),
            (IDC_TAB_APPS, "Ứng dụng", 433, 86),
            (IDC_TAB_SYS, "Hệ thống", 521, 84),
        ] {
            let _ = add(
                hwnd,
                &Ctl {
                    cls: "BUTTON",
                    text: label,
                    style: BS_OWNERDRAW | WS_TABSTOP,
                    rect: (x, 17, w, 28),
                    id,
                    font: semi,
                },
            );
        }

        // --- TAB 0: Cơ bản (Card 1 y=64..204, Card 2 y=218..506) ---
        toggle_row(hwnd, 66, 48, IDC_ENABLED);
        // Segmented Telex | VNI | VIQR (inside track x=398..594, y=126..152)
        for (id, x) in [(IDC_M_TELEX, 401), (IDC_M_VNI, 465), (IDC_M_VIQR, 529)] {
            let _ = add(
                hwnd,
                &Ctl {
                    cls: "BUTTON",
                    text: "",
                    style: BS_OWNERDRAW | WS_TABSTOP,
                    rect: (x, 128, 62, 22),
                    id,
                    font: semi,
                },
            );
        }
        let _ = add(
            hwnd,
            &Ctl {
                cls: "BUTTON",
                text: "",
                style: BS_OWNERDRAW | WS_TABSTOP,
                rect: (398, 170, 196, 26),
                id: IDC_HOTKEY_BTN,
                font: body,
            },
        );

        // Card 2 rows (y=220..504, 6 rows x 47px)
        toggle_row(hwnd, 220, 47, IDC_MODERN);
        toggle_row(hwnd, 267, 47, IDC_SMART);
        toggle_row(hwnd, 314, 47, IDC_AUTOCORR);
        toggle_row(hwnd, 361, 47, IDC_W_UHORN);
        toggle_row(hwnd, 408, 47, IDC_FIX_AUTO);
        // Remote Desktop 2-way segmented control (inside track x=372..594, y=466..492)
        for (id, x) in [(IDC_RM_YIELD, 375), (IDC_RM_LOCAL, 484)] {
            let _ = add(
                hwnd,
                &Ctl {
                    cls: "BUTTON",
                    text: "",
                    style: BS_OWNERDRAW | WS_TABSTOP,
                    rect: (x, 468, 107, 22),
                    id,
                    font: semi,
                },
            );
        }

        // --- TAB 1: Gõ tắt ---
        toggle_row(hwnd, 66, 48, IDC_MACRO_EN);
        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: "Mỗi dòng 1 quy tắc:  viết_tắt = nội dung   (VD:  vn = Việt Nam)",
                style: SS_NOPREFIX,
                rect: (36, 134, 450, 18),
                id: IDC_LBL_MACRO_HINT,
                font: sub,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "BUTTON",
                text: "",
                style: BS_OWNERDRAW | WS_TABSTOP,
                rect: (514, 128, 80, 26),
                id: IDC_SAVE_MACRO,
                font: semi,
            },
        );
        let ed_m = add(
            hwnd,
            &Ctl {
                cls: "EDIT",
                text: &format_macro_lines(&rt.macros),
                style: ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | WS_VSCROLL | WS_TABSTOP,
                rect: (44, 168, 540, 322),
                id: IDC_MACROS,
                font: body,
            },
        );
        apply_control_theme(ed_m, dark);

        // --- TAB 2: Ứng dụng ---
        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: "Ứng dụng luôn để Tiếng Anh (mỗi dòng 1 tên .exe, VD: code.exe):",
                style: SS_NOPREFIX,
                rect: (36, 80, 456, 18),
                id: IDC_LBL_APPS,
                font: sub,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "BUTTON",
                text: "",
                style: BS_OWNERDRAW | WS_TABSTOP,
                rect: (514, 74, 80, 26),
                id: IDC_SAVE_APPS,
                font: semi,
            },
        );
        let ed_a = add(
            hwnd,
            &Ctl {
                cls: "EDIT",
                text: &rt.bypass_apps.join("\r\n"),
                style: ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | WS_VSCROLL | WS_TABSTOP,
                rect: (44, 112, 540, 154),
                id: IDC_APPS,
                font: body,
            },
        );
        apply_control_theme(ed_a, dark);

        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: "Tên máy từ xa (tab trình duyệt trùng tên sẽ tự nhường):",
                style: SS_NOPREFIX,
                rect: (36, 308, 536, 18),
                id: IDC_LBL_HOSTS,
                font: sub,
            },
        );
        let ed_h = add(
            hwnd,
            &Ctl {
                cls: "EDIT",
                text: &rt.remote_hosts.join("\r\n"),
                style: ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | WS_VSCROLL | WS_TABSTOP,
                rect: (44, 340, 540, 150),
                id: IDC_HOSTS,
                font: body,
            },
        );
        apply_control_theme(ed_h, dark);

        // --- TAB 3: Hệ thống (matches macOS System tab) ---
        let _ = add(
            hwnd,
            &Ctl {
                cls: "BUTTON",
                text: "",
                style: BS_OWNERDRAW | WS_TABSTOP,
                rect: (500, 77, 94, 28),
                id: IDC_UPDATE,
                font: semi,
            },
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "BUTTON",
                text: "",
                style: BS_OWNERDRAW | WS_TABSTOP,
                rect: (474, 127, 120, 28),
                id: IDC_ADMIN_BTN,
                font: body,
            },
        );
        for (id, x) in [(IDC_CLIP_1, 330), (IDC_CLIP_2, 420), (IDC_CLIP_3, 510)] {
            let _ = add(
                hwnd,
                &Ctl {
                    cls: "BUTTON",
                    text: "",
                    style: BS_OWNERDRAW | WS_TABSTOP,
                    rect: (x, 245, 84, 26),
                    id,
                    font: sub,
                },
            );
        }
        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: "",
                style: SS_NOPREFIX,
                rect: (24, 308, 580, 20),
                id: IDC_TOAST,
                font: sub,
            },
        );

        // --- Delicate centered macOS-style footer ---
        let ver_text = format!(
            "EnVi v{} · Gõ phím 100% Offline · 197.394 từ",
            env!("CARGO_PKG_VERSION")
        );
        let _ = add(
            hwnd,
            &Ctl {
                cls: "STATIC",
                text: &ver_text,
                style: SS_NOPREFIX | SS_CENTER,
                rect: (20, 517, 588, 18),
                id: IDC_FOOTER,
                font: mini,
            },
        );

        switch_tab(hwnd, 0);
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

        // --- Unified Top Header (Brand left + Floating Capsule Tab Bar right) ---
        aa_round_rect(
            hdc,
            (sc(20), sc(14), sc(34), sc(34)),
            scf(9.0),
            t.badge_red,
            None,
        );
        let _ = SetBkMode(hdc, TRANSPARENT);
        let title_f = FONT_TITLE.load(Ordering::Relaxed) as *mut c_void;
        let mini_f = FONT_MINI.load(Ordering::Relaxed) as *mut c_void;

        let old_f = SelectObject(hdc, title_f);
        let _ = SetTextColor(hdc, rgb(0xFF, 0xFF, 0xFF));
        let mut badge_rc = RECT {
            left: sc(20),
            top: sc(14),
            right: sc(54),
            bottom: sc(48),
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
            left: sc(64),
            top: sc(13),
            right: sc(240),
            bottom: sc(33),
        };
        let t_w = to_wide("EnVi");
        let _ = DrawTextW(hdc, t_w.as_ptr(), -1, &mut title_rc, DT_SINGLELINE);

        // Live green dot + "Đang hoạt động"
        aa_circle(hdc, scf(64.0), scf(38.0), scf(7.0), t.green);
        let _ = SelectObject(hdc, mini_f);
        let _ = SetTextColor(hdc, t.green);
        let mut st_rc = RECT {
            left: sc(75),
            top: sc(34),
            right: sc(240),
            bottom: sc(49),
        };
        let s_w = to_wide("Đang hoạt động");
        let _ = DrawTextW(hdc, s_w.as_ptr(), -1, &mut st_rc, DT_SINGLELINE);
        let _ = SelectObject(hdc, old_f);

        // Floating Capsule Tab Bar container (right side of header)
        aa_round_rect(
            hdc,
            (sc(272), sc(14), sc(336), sc(34)),
            scf(17.0),
            t.seg_track,
            Some(t.border),
        );

        let div_br = CreateSolidBrush(t.divider);
        let draw_div = |y: i32| {
            let r = RECT {
                left: sc(74),
                top: sc(y),
                right: sc(594),
                bottom: sc(y) + 1,
            };
            let _ = FillRect(hdc, &r, div_br);
        };

        match ACTIVE_TAB.load(Ordering::Relaxed) {
            0 => {
                // Card 1 (y=64..204)
                draw_card(hdc, (sc(20), sc(64), sc(588), sc(140)));
                // Row 2: Kiểu gõ
                draw_vector_tile(
                    hdc,
                    sc(36),
                    sc(126),
                    IconKind::Keyboard,
                    rgb(0x00, 0x71, 0xE3),
                );
                draw_row_text(
                    hdc,
                    sc(74),
                    sc(117),
                    sc(390),
                    "Kiểu gõ",
                    Some("Telex mở rộng hỗ trợ w/]/[ → ư/ơ và hoàn tác đúp phím"),
                );
                aa_round_rect(
                    hdc,
                    (sc(398), sc(126), sc(196), sc(26)),
                    scf(7.0),
                    t.seg_track,
                    Some(t.border),
                );
                draw_div(162);
                // Row 3: Phím tắt chuyển V ↔ E
                draw_vector_tile(
                    hdc,
                    sc(36),
                    sc(170),
                    IconKind::Shortcut,
                    rgb(0x63, 0x66, 0xF1),
                );
                draw_row_text(hdc, sc(74), sc(162), sc(390), "Phím tắt chuyển V ↔ E", None);

                // Card 2 (y=218..506)
                draw_card(hdc, (sc(20), sc(218), sc(588), sc(288)));
                // Row 6: Điều khiển từ xa
                draw_vector_tile(
                    hdc,
                    sc(36),
                    sc(466),
                    IconKind::Monitor,
                    rgb(0x93, 0x33, 0xEA),
                );
                draw_row_text(
                    hdc,
                    sc(74),
                    sc(456),
                    sc(364),
                    "Điều khiển từ xa",
                    Some("Chọn gõ trực tiếp nếu máy xa chưa cài bộ gõ Việt"),
                );
                aa_round_rect(
                    hdc,
                    (sc(372), sc(466), sc(222), sc(26)),
                    scf(7.0),
                    t.seg_track,
                    Some(t.border),
                );
            }
            1 => {
                draw_card(hdc, (sc(20), sc(64), sc(588), sc(442)));
                draw_div(118);
                aa_round_rect(
                    hdc,
                    (sc(36), sc(160), sc(556), sc(336)),
                    scf(9.0),
                    t.input_bg,
                    Some(t.border),
                );
            }
            2 => {
                draw_card(hdc, (sc(20), sc(64), sc(588), sc(216)));
                aa_round_rect(
                    hdc,
                    (sc(36), sc(106), sc(556), sc(164)),
                    scf(9.0),
                    t.input_bg,
                    Some(t.border),
                );
                draw_card(hdc, (sc(20), sc(292), sc(588), sc(214)));
                aa_round_rect(
                    hdc,
                    (sc(36), sc(332), sc(556), sc(164)),
                    scf(9.0),
                    t.input_bg,
                    Some(t.border),
                );
            }
            _ => {
                // Card 1: System integration (y=64..216)
                draw_card(hdc, (sc(20), sc(64), sc(588), sc(152)));
                draw_vector_tile(
                    hdc,
                    sc(36),
                    sc(78),
                    IconKind::Refresh,
                    rgb(0x00, 0x71, 0xE3),
                );
                draw_row_text(
                    hdc,
                    sc(74),
                    sc(68),
                    sc(490),
                    "Kiểm tra cập nhật (chữ ký số)",
                    Some("Tự kiểm tra ngầm · Hỏi trước khi cài"),
                );
                draw_div(116);
                draw_vector_tile(
                    hdc,
                    sc(36),
                    sc(128),
                    IconKind::Shield,
                    rgb(0x28, 0xA7, 0x45),
                );
                draw_row_text(
                    hdc,
                    sc(74),
                    sc(118),
                    sc(464),
                    "Quyền Quản trị (Admin)",
                    Some("Gõ mượt trong Task Manager và ứng dụng chạy Admin"),
                );
                draw_div(166);
                draw_vector_tile(
                    hdc,
                    sc(36),
                    sc(178),
                    IconKind::HalfMoon,
                    rgb(0x63, 0x66, 0xF1),
                );
                draw_row_text(
                    hdc,
                    sc(74),
                    sc(168),
                    sc(490),
                    "Giao diện Sáng / Tối",
                    Some("Tự động đồng bộ theo chủ đề hệ thống Windows"),
                );

                // Card 2: Clipboard charset quick tools (y=230..286)
                draw_card(hdc, (sc(20), sc(230), sc(588), sc(56)));
                draw_vector_tile(
                    hdc,
                    sc(36),
                    sc(245),
                    IconKind::Clipboard,
                    rgb(0x6E, 0x73, 0x7F),
                );
                draw_row_text(hdc, sc(74), sc(237), sc(322), "Chuyển mã Clipboard", None);
            }
        }
        let _ = DeleteObject(div_br);
        let _ = EndPaint(hwnd, &ps);
    }

    unsafe fn draw_seg_item(dis: &DRAWITEMSTRUCT, label: &str, active: bool, capsule: bool) {
        let t = current_theme();
        let track_br = CreateSolidBrush(t.seg_track);
        let _ = FillRect(dis.hdc, &dis.rc_item, track_br);
        let _ = DeleteObject(track_br);

        let w = dis.rc_item.right - dis.rc_item.left;
        let h = dis.rc_item.bottom - dis.rc_item.top;
        let radius = if capsule { scf(14.0) } else { scf(5.5) };
        let focused = (dis.item_state & 0x0010) != 0;
        if active {
            aa_round_rect(
                dis.hdc,
                (dis.rc_item.left, dis.rc_item.top, w, h),
                radius,
                t.seg_active,
                Some(if focused {
                    t.accent
                } else {
                    t.seg_active_border
                }),
            );
        } else if focused {
            aa_round_rect(
                dis.hdc,
                (dis.rc_item.left, dis.rc_item.top, w, h),
                radius,
                t.seg_track,
                Some(t.accent),
            );
        }

        let _ = SetBkMode(dis.hdc, TRANSPARENT);
        let _ = SetTextColor(dis.hdc, if active { t.text } else { t.muted });
        let f = if active {
            FONT_SEMI.load(Ordering::Relaxed) as *mut c_void
        } else {
            FONT_SUB.load(Ordering::Relaxed) as *mut c_void
        };
        let old_f = SelectObject(dis.hdc, f);
        let txt = to_wide(label);
        let mut r = RECT {
            left: dis.rc_item.left,
            top: dis.rc_item.top,
            right: dis.rc_item.right,
            bottom: dis.rc_item.bottom,
        };
        let _ = DrawTextW(
            dis.hdc,
            txt.as_ptr(),
            -1,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        let _ = SelectObject(dis.hdc, old_f);
    }

    unsafe fn draw_pill_button(
        dis: &DRAWITEMSTRUCT,
        label: &str,
        bg_outside: *mut c_void,
        fill: u32,
        border: Option<u32>,
        fg: u32,
        bold: bool,
    ) {
        let _ = FillRect(dis.hdc, &dis.rc_item, bg_outside);
        let w = dis.rc_item.right - dis.rc_item.left;
        let h = dis.rc_item.bottom - dis.rc_item.top;
        let focused = (dis.item_state & 0x0010) != 0;
        let b = if focused {
            Some(current_theme().accent)
        } else {
            border
        };
        aa_round_rect(
            dis.hdc,
            (dis.rc_item.left, dis.rc_item.top, w, h),
            scf(7.0),
            fill,
            b,
        );
        let _ = SetBkMode(dis.hdc, TRANSPARENT);
        let _ = SetTextColor(dis.hdc, fg);
        let f = if bold {
            FONT_SEMI.load(Ordering::Relaxed) as *mut c_void
        } else {
            FONT_SUB.load(Ordering::Relaxed) as *mut c_void
        };
        let old_f = SelectObject(dis.hdc, f);
        let txt = to_wide(label);
        let mut r = RECT {
            left: dis.rc_item.left,
            top: dis.rc_item.top,
            right: dis.rc_item.right,
            bottom: dis.rc_item.bottom,
        };
        let _ = DrawTextW(
            dis.hdc,
            txt.as_ptr(),
            -1,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        let _ = SelectObject(dis.hdc, old_f);
    }

    unsafe fn draw_dropdown_pill(dis: &DRAWITEMSTRUCT, label: &str) {
        let t = current_theme();
        let card_br = BRUSH_CARD.load(Ordering::Relaxed) as *mut c_void;
        let _ = FillRect(dis.hdc, &dis.rc_item, card_br);
        let w = dis.rc_item.right - dis.rc_item.left;
        let h = dis.rc_item.bottom - dis.rc_item.top;
        let focused = (dis.item_state & 0x0010) != 0;
        aa_round_rect(
            dis.hdc,
            (dis.rc_item.left, dis.rc_item.top, w, h),
            scf(7.0),
            t.input_bg,
            Some(if focused { t.accent } else { t.border }),
        );
        let _ = SetBkMode(dis.hdc, TRANSPARENT);
        let f = FONT_SUB.load(Ordering::Relaxed) as *mut c_void;
        let old_f = SelectObject(dis.hdc, f);
        let _ = SetTextColor(dis.hdc, t.text);
        let mut r_left = RECT {
            left: dis.rc_item.left + sc(10),
            top: dis.rc_item.top,
            right: dis.rc_item.right - sc(22),
            bottom: dis.rc_item.bottom,
        };
        let txt = to_wide(label);
        let _ = DrawTextW(
            dis.hdc,
            txt.as_ptr(),
            -1,
            &mut r_left,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let _ = SelectObject(dis.hdc, old_f);
        let cx = (dis.rc_item.right - sc(13)) as f32;
        let cy = ((dis.rc_item.top + dis.rc_item.bottom) as f32) * 0.5;
        aa_chevron_down(dis.hdc, cx, cy, scf(3.5), t.muted);
    }

    unsafe fn draw_toggle_row(
        dis: &DRAWITEMSTRUCT,
        title: &str,
        subtitle: &str,
        on: bool,
        has_divider: bool,
    ) {
        let t = current_theme();
        let card_br = BRUSH_CARD.load(Ordering::Relaxed) as *mut c_void;
        let _ = FillRect(dis.hdc, &dis.rc_item, card_br);
        let hovered = HOVER_ID.load(Ordering::Relaxed) == dis.ctl_id as usize;
        if hovered {
            let w = dis.rc_item.right - dis.rc_item.left;
            let h = (dis.rc_item.bottom - dis.rc_item.top) - sc(4);
            aa_round_rect(
                dis.hdc,
                (dis.rc_item.left, dis.rc_item.top + sc(2), w, h),
                scf(9.0),
                t.row_hover,
                None,
            );
        }

        let (icon_kind, tint) = toggle_badge(dis.ctl_id as usize);
        let ico_s = sc(26);
        let ico_x = dis.rc_item.left + sc(10);
        let ico_y = dis.rc_item.top + ((dis.rc_item.bottom - dis.rc_item.top) - ico_s) / 2;
        draw_vector_tile(dis.hdc, ico_x, ico_y, icon_kind, tint);

        let sw_w = sc(36);
        let sw_h = sc(20);
        let sw_x = dis.rc_item.right - sw_w - sc(10);
        let sw_y = dis.rc_item.top + ((dis.rc_item.bottom - dis.rc_item.top) - sw_h) / 2;
        let text_x = ico_x + ico_s + sc(12);
        draw_row_text(
            dis.hdc,
            text_x,
            dis.rc_item.top,
            sw_x - sc(14),
            title,
            Some(subtitle),
        );

        let track_color = if on { t.accent } else { t.toggle_off };
        let focused = (dis.item_state & 0x0010) != 0;
        aa_round_rect(
            dis.hdc,
            (sw_x, sw_y, sw_w, sw_h),
            (sw_h as f32) / 2.0,
            track_color,
            if focused { Some(t.accent) } else { None },
        );

        let pad = scf(2.5);
        let knob_d = (sw_h as f32) - pad * 2.0;
        let knob_x = if on {
            (sw_x + sw_w) as f32 - pad - knob_d - 0.5
        } else {
            sw_x as f32 + pad + 0.5
        };
        aa_circle_alpha(
            dis.hdc,
            knob_x,
            sw_y as f32 + pad + scf(0.8),
            knob_d,
            rgb(0, 0, 0),
            42,
        );
        aa_circle(dis.hdc, knob_x, sw_y as f32 + pad, knob_d, t.knob);

        if has_divider {
            let div_br = CreateSolidBrush(t.divider);
            let div_rc = RECT {
                left: text_x,
                top: dis.rc_item.bottom - 1,
                right: dis.rc_item.right - sc(8),
                bottom: dis.rc_item.bottom,
            };
            let _ = FillRect(dis.hdc, &div_rc, div_br);
            let _ = DeleteObject(div_br);
        }
    }

    unsafe fn draw_owner_item(dis: &DRAWITEMSTRUCT) {
        let t = current_theme();
        let card_br = BRUSH_CARD.load(Ordering::Relaxed) as *mut c_void;
        let cid = dis.ctl_id as usize;
        let pressed = (dis.item_state & 0x0001) != 0;

        if let Some((flag, title, sub, div)) = toggle_meta(cid) {
            draw_toggle_row(dis, title, sub, flag.load(Ordering::Relaxed), div);
            return;
        }
        match cid {
            IDC_TAB_BASIC | IDC_TAB_MACRO | IDC_TAB_APPS | IDC_TAB_SYS => {
                let idx = match cid {
                    IDC_TAB_MACRO => 1,
                    IDC_TAB_APPS => 2,
                    IDC_TAB_SYS => 3,
                    _ => 0,
                };
                let title = match idx {
                    1 => "Gõ tắt",
                    2 => "Ứng dụng",
                    3 => "Hệ thống",
                    _ => "Cơ bản",
                };
                draw_seg_item(dis, title, ACTIVE_TAB.load(Ordering::Relaxed) == idx, true);
            }
            IDC_M_TELEX | IDC_M_VNI | IDC_M_VIQR => {
                let idx = match cid {
                    IDC_M_VNI => 1,
                    IDC_M_VIQR => 2,
                    _ => 0,
                };
                let title = match idx {
                    1 => "VNI",
                    2 => "VIQR",
                    _ => "Telex",
                };
                draw_seg_item(dis, title, ST_METHOD.load(Ordering::Relaxed) == idx, false);
            }
            IDC_RM_YIELD | IDC_RM_LOCAL => {
                let idx = usize::from(cid == IDC_RM_LOCAL);
                let title = if idx == 0 {
                    "Tự nhường"
                } else {
                    "Gõ trực tiếp"
                };
                draw_seg_item(dis, title, ST_REMOTE.load(Ordering::Relaxed) == idx, false);
            }
            IDC_HOTKEY_BTN => {
                let idx = ST_HOTKEY
                    .load(Ordering::Relaxed)
                    .min(HOTKEY_LABELS.len() - 1);
                draw_dropdown_pill(dis, HOTKEY_LABELS[idx]);
            }
            IDC_UPDATE => draw_pill_button(
                dis,
                "Cập nhật",
                card_br,
                if pressed {
                    t.accent_press
                } else if HOVER_ID.load(Ordering::Relaxed) == cid {
                    t.accent_hover
                } else {
                    t.accent
                },
                None,
                rgb(0xFF, 0xFF, 0xFF),
                true,
            ),
            IDC_SAVE_MACRO | IDC_SAVE_APPS => draw_pill_button(
                dis,
                "Lưu",
                card_br,
                if pressed {
                    t.accent_press
                } else if HOVER_ID.load(Ordering::Relaxed) == cid {
                    t.accent_hover
                } else {
                    t.accent
                },
                None,
                rgb(0xFF, 0xFF, 0xFF),
                true,
            ),
            IDC_ADMIN_BTN => draw_pill_button(
                dis,
                "Khởi chạy Admin",
                card_br,
                if pressed { t.seg_track } else { t.input_bg },
                Some(t.border),
                t.text,
                false,
            ),
            IDC_CLIP_1 | IDC_CLIP_2 | IDC_CLIP_3 => {
                let label = match cid {
                    IDC_CLIP_2 => "TCVN3 → Uni",
                    IDC_CLIP_3 => "Uni → VNI",
                    _ => "Uni → TCVN3",
                };
                draw_pill_button(
                    dis,
                    label,
                    card_br,
                    if pressed { t.seg_track } else { t.input_bg },
                    Some(t.border),
                    t.text,
                    false,
                );
            }
            _ => {}
        }
    }

    unsafe extern "system" fn settings_wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            settings_wnd_proc_inner(hwnd, msg, w_param, l_param)
        }))
        .unwrap_or(0)
    }

    unsafe fn settings_wnd_proc_inner(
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
            WM_SETCURSOR => {
                let target = w_param as *mut c_void;
                let cid = if !target.is_null() && target != hwnd {
                    GetDlgCtrlID(target) as usize
                } else {
                    0
                };
                let interactive = toggle_meta(cid).is_some()
                    || matches!(
                        cid,
                        IDC_TAB_BASIC
                            | IDC_TAB_MACRO
                            | IDC_TAB_APPS
                            | IDC_TAB_SYS
                            | IDC_M_TELEX
                            | IDC_M_VNI
                            | IDC_M_VIQR
                            | IDC_RM_YIELD
                            | IDC_RM_LOCAL
                            | IDC_HOTKEY_BTN
                            | IDC_SAVE_MACRO
                            | IDC_SAVE_APPS
                            | IDC_UPDATE
                            | IDC_ADMIN_BTN
                            | IDC_CLIP_1
                            | IDC_CLIP_2
                            | IDC_CLIP_3
                    );
                let new_hover = if interactive { cid } else { 0 };
                let prev = HOVER_ID.swap(new_hover, Ordering::Relaxed);
                if prev != new_hover {
                    for id in [prev, new_hover] {
                        if id != 0 {
                            let h = GetDlgItem(hwnd, id as i32);
                            if !h.is_null() {
                                let _ = InvalidateRect(h, ptr::null(), 0);
                            }
                        }
                    }
                }
                if interactive {
                    // IDC_HAND = 32649
                    let _ = SetCursor(LoadCursorW(ptr::null_mut(), 32649usize as *const u16));
                    return 1;
                }
                DefWindowProcW(hwnd, msg, w_param, l_param)
            }
            WM_MOUSEMOVE => {
                let prev = HOVER_ID.swap(0, Ordering::Relaxed);
                if prev != 0 {
                    let h = GetDlgItem(hwnd, prev as i32);
                    if !h.is_null() {
                        let _ = InvalidateRect(h, ptr::null(), 0);
                    }
                }
                0
            }
            WM_DRAWITEM => {
                if l_param != 0 {
                    let dis = &*(l_param as *const DRAWITEMSTRUCT);
                    draw_owner_item(dis);
                }
                1
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let hdc = w_param as *mut c_void;
                let ctrl = l_param as *mut c_void;
                let cid = GetDlgCtrlID(ctrl) as usize;
                let t = current_theme();
                let on_bg = matches!(cid, IDC_FOOTER | IDC_TOAST);
                let fg = if cid == IDC_TOAST { t.accent } else { t.muted };
                let _ = SetTextColor(hdc, fg);
                let _ = SetBkColor(hdc, if on_bg { t.bg } else { t.card });
                if on_bg {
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
                if id == IDC_ENABLED {
                    let tray = TRAY_HWND.load(Ordering::Relaxed) as *mut c_void;
                    if !tray.is_null() {
                        let _ = PostMessageW(tray, WM_COMMAND, IDM_TOGGLE_ALL, 0);
                    }
                    return 0;
                }
                if let Some((flag, _, _, _)) = toggle_meta(id) {
                    let prev = flag.load(Ordering::Relaxed);
                    flag.store(!prev, Ordering::Relaxed);
                    let h = GetDlgItem(hwnd, id as i32);
                    if !h.is_null() {
                        let _ = InvalidateRect(h, ptr::null(), 0);
                    }
                    save_now(hwnd);
                    return 0;
                }
                let tray = TRAY_HWND.load(Ordering::Relaxed) as *mut c_void;
                match id {
                    IDC_TAB_BASIC => switch_tab(hwnd, 0),
                    IDC_TAB_MACRO => switch_tab(hwnd, 1),
                    IDC_TAB_APPS => switch_tab(hwnd, 2),
                    IDC_TAB_SYS => switch_tab(hwnd, 3),
                    IDC_M_TELEX | IDC_M_VNI | IDC_M_VIQR => {
                        let idx = match id {
                            IDC_M_VNI => 1,
                            IDC_M_VIQR => 2,
                            _ => 0,
                        };
                        ST_METHOD.store(idx, Ordering::Relaxed);
                        for cid in [IDC_M_TELEX, IDC_M_VNI, IDC_M_VIQR] {
                            let h = GetDlgItem(hwnd, cid as i32);
                            if !h.is_null() {
                                let _ = InvalidateRect(h, ptr::null(), 0);
                            }
                        }
                        save_now(hwnd);
                    }
                    IDC_RM_YIELD | IDC_RM_LOCAL => {
                        ST_REMOTE.store(usize::from(id == IDC_RM_LOCAL), Ordering::Relaxed);
                        for cid in [IDC_RM_YIELD, IDC_RM_LOCAL] {
                            let h = GetDlgItem(hwnd, cid as i32);
                            if !h.is_null() {
                                let _ = InvalidateRect(h, ptr::null(), 0);
                            }
                        }
                        save_now(hwnd);
                    }
                    IDC_HOTKEY_BTN => open_hotkey_menu(hwnd),
                    IDC_SAVE_MACRO | IDC_SAVE_APPS => save_now(hwnd),
                    IDC_UPDATE => {
                        if !tray.is_null() {
                            let _ = PostMessageW(tray, WM_COMMAND, IDM_UPDATE_NOW, 0);
                            set_toast(hwnd, "Đang kiểm tra bản mới. Kết quả hiện ở khay hệ thống.");
                        }
                    }
                    IDC_ADMIN_BTN => {
                        if !tray.is_null() {
                            let _ = PostMessageW(tray, WM_COMMAND, IDM_ELEVATE, 0);
                        }
                    }
                    IDC_CLIP_1 => {
                        if !tray.is_null() {
                            let _ = PostMessageW(tray, WM_COMMAND, IDM_CLIP_TCVN3, 0);
                            set_toast(
                                hwnd,
                                "Đang chuyển sang TCVN3. Kết quả hiện ở khay hệ thống.",
                            );
                        }
                    }
                    IDC_CLIP_2 => {
                        if !tray.is_null() {
                            let _ = PostMessageW(tray, WM_COMMAND, IDM_CLIP_TO_UNI, 0);
                            set_toast(
                                hwnd,
                                "Đang chuyển sang Unicode. Kết quả hiện ở khay hệ thống.",
                            );
                        }
                    }
                    IDC_CLIP_3 => {
                        if !tray.is_null() {
                            let _ = PostMessageW(tray, WM_COMMAND, IDM_CLIP_VNI, 0);
                            set_toast(hwnd, "Đang chuyển sang VNI. Kết quả hiện ở khay hệ thống.");
                        }
                    }
                    IDCANCEL => {
                        save_edited_text(hwnd);
                        let _ = DestroyWindow(hwnd);
                    }
                    _ => {}
                }
                0
            }
            WM_ACTIVATE => {
                if w_param & 0xFFFF != 0 {
                    refresh_states(hwnd);
                }
                DefWindowProcW(hwnd, msg, w_param, l_param)
            }
            WM_CLOSE => {
                save_edited_text(hwnd);
                let _ = DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                HOVER_ID.store(0, Ordering::Relaxed);
                SETTINGS_HWND.store(0, Ordering::Relaxed);
                // Reclaim UI working-set pages immediately back to Windows when Settings closes.
                let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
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
            let cls = to_wide("EnViSettingsWindowClass");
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
            let title = to_wide("Cài đặt EnVi");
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
