// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Windows System Tray (`Shell_NotifyIconW`) + live `WH_KEYBOARD_LL` + `SendInput` Unicode host.
//!
//! All Win32 FFI calls are strictly isolated to `#[cfg(target_os = "windows")]` with `catch_unwind`
//! guards and clean teardown (`UnhookWindowsHookEx` + `Shell_NotifyIconW(NIM_DELETE)`).

#[cfg(not(target_os = "windows"))]
pub fn run_windows_tray_ime() {
    println!("EnVi tray host is only available on Windows.");
}

#[cfg(target_os = "windows")]
pub fn run_windows_tray_ime() {
    win32_impl::run();
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code, clippy::upper_case_acronyms)]
mod win32_impl {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::windows::process::CommandExt;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

    use std::sync::Mutex;

    use envi_runtime::{generate_synthetic_nonce, title_matches_remote_host, ToggleHotkey};
    use ime_protocol::{InputMethod, KeyModifiers, LayoutConfig};

    use crate::settings::{self, english, tr};
    use crate::win32_secret;
    use crate::win_controller::{WinDirective, WinFocusInfo, WinKeyEvent, WinSession};

    /// Per-process random synthetic event nonce (initialized on startup via `envi_runtime`).
    static SYNTHETIC_TAG: AtomicUsize = AtomicUsize::new(0x4556_5253);
    /// Registered `TaskbarCreated` message ID so the V/E tray icon auto-recovers if Explorer restarts.
    static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
    /// Bản mở sau nhờ bản đang chạy hiện Cài đặt. Thông điệp riêng vì UIPI chặn WM_COMMAND từ quyền thấp.
    static OPEN_SETTINGS_MSG: AtomicU32 = AtomicU32::new(0);
    static QUIT_RIVALS: AtomicBool = AtomicBool::new(true);
    static TOGGLE_SOUND: AtomicBool = AtomicBool::new(false);

    fn synthetic_tag() -> usize {
        SYNTHETIC_TAG.load(Ordering::Relaxed)
    }
    const WH_KEYBOARD_LL: i32 = 13;
    const VK_LWIN: i32 = 0x5B;
    const VK_RWIN: i32 = 0x5C;
    const WM_GETTEXT: u32 = 0x000D;
    const SMTO_BLOCK: u32 = 0x0001;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    const VK_RMENU: i32 = 0xA5;
    const WH_MOUSE_LL: i32 = 14;
    const WM_KEYDOWN: usize = 0x0100;
    const WM_KEYUP: usize = 0x0101;
    const WM_SYSKEYDOWN: usize = 0x0104;
    const WM_SYSKEYUP: usize = 0x0105;
    const WM_LBUTTONDOWN: usize = 0x0201;
    const WM_RBUTTONDOWN: usize = 0x0204;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const WM_USER: u32 = 0x0400;
    const WM_TRAYICON: u32 = WM_USER + 1;
    const WM_COMMAND: u32 = 0x0111;
    const WM_DESTROY: u32 = 0x0002;
    const WM_QUERYENDSESSION: u32 = 0x0011;
    const WM_ENDSESSION: u32 = 0x0016;
    const WM_POWERBROADCAST: u32 = 0x0218;
    const WM_RBUTTONUP: usize = 0x0205;
    const WM_LBUTTONUP: usize = 0x0202;

    const NIM_ADD: u32 = 0x0000_0000;
    const NIM_MODIFY: u32 = 0x0000_0001;
    const NIM_DELETE: u32 = 0x0000_0002;
    const NIF_MESSAGE: u32 = 0x0000_0001;
    const NIF_ICON: u32 = 0x0000_0002;
    const NIF_TIP: u32 = 0x0000_0004;

    const IMAGE_ICON: u32 = 1;
    const LR_LOADFROMFILE: u32 = 0x0000_0010;
    const IDI_APPLICATION: *const u16 = 32512usize as *const u16;

    const MF_STRING: u32 = 0x0000_0000;
    const MF_POPUP: u32 = 0x0000_0010;
    const MF_SEPARATOR: u32 = 0x0000_0800;
    const MF_CHECKED: u32 = 0x0000_0008;
    const TPM_RIGHTBUTTON: u32 = 0x0002;

    const IDM_TOGGLE: usize = 1001;
    const IDM_TELEX: usize = 1002;
    const IDM_VNI: usize = 1003;
    const IDM_VIQR: usize = 1004;
    const IDM_SETTINGS: usize = 1005;
    const IDM_EXIT: usize = 1006;
    const IDM_ELEVATE: usize = 1007;
    const IDM_RELOAD: usize = 1008;
    const IDM_DIAG: usize = 1009;
    const IDM_CLIP_TCVN3: usize = 1010;
    const IDM_CLIP_TO_UNI: usize = 1011;
    const IDM_CLIP_VNI: usize = 1012;
    const IDM_UPDATE_NOW: usize = 1015;
    const IDM_CHECK_UPDATE: usize = 1016;
    const IDM_CLIP_VNI_TO_UNI: usize = 1017;
    const IDM_CLIP_STRIP: usize = 1018;
    const IDM_CLIP_UPPER: usize = 1019;
    const IDM_CLIP_LOWER: usize = 1020;
    const IDM_CLIP_TITLE: usize = 1021;
    const IDM_CLIP_INVERT: usize = 1022;
    const IDM_CLIP_AUTO_UNI: usize = 1023;
    const IDM_TOGGLE_ALL: usize = 1025;
    const IDM_SAVE_TYPING: usize = 1026;
    /// Yêu cầu luồng cửa sổ cập nhật biểu tượng khay ngoài `WH_KEYBOARD_LL` (0 RPC trên đường nóng).
    const IDM_SYNC_TRAY: usize = 1027;
    const SW_SHOWNORMAL: i32 = 1;
    const SM_CXSMICON: i32 = 49;
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const KEYEVENTF_UNICODE: u32 = 0x0004;

    const VK_BACK: u16 = 0x08;
    const VK_TAB: u16 = 0x09;
    const VK_RETURN: u16 = 0x0D;
    const VK_SHIFT: i32 = 0x10;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: i32 = 0x12;
    const VK_CAPITAL: i32 = 0x14;
    const VK_PRIOR: u16 = 0x21;
    const VK_NEXT: u16 = 0x22;
    const VK_END: u16 = 0x23;
    const VK_HOME: u16 = 0x24;
    const VK_LEFT: u16 = 0x25;
    const VK_UP: u16 = 0x26;
    const VK_RIGHT: u16 = 0x27;
    const VK_DOWN: u16 = 0x28;
    const VK_DELETE: u16 = 0x2E;
    const VK_ESCAPE: u16 = 0x1B;
    const VK_E: u16 = 0x45;
    const VK_L: u16 = 0x4C;
    const VK_Z: u16 = 0x5A;
    const VK_F5: u16 = 0x74;
    const VK_F6: u16 = 0x75;
    const VK_F9: u16 = 0x78;
    const VK_LSHIFT: u32 = 0xA0;
    const VK_RSHIFT: u32 = 0xA1;
    const VK_LCONTROL: u32 = 0xA2;
    const VK_RCONTROL: u32 = 0xA3;
    const VK_PACKET: u32 = 0xE7;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    #[repr(C)]
    struct KBDLLHOOKSTRUCT {
        vk_code: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MSG {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: POINT,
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
    struct ICONINFO {
        f_icon: i32,
        x_hotspot: u32,
        y_hotspot: u32,
        hbm_mask: *mut c_void,
        hbm_color: *mut c_void,
    }

    #[repr(C)]
    struct NOTIFYICONDATAW {
        cb_size: u32,
        h_wnd: *mut c_void,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: *mut c_void,
        sz_tip: [u16; 128],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KEYBDINPUT {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union INPUT_UNION {
        ki: KEYBDINPUT,
        _pad: [u8; 32],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct INPUT {
        r#type: u32,
        u: INPUT_UNION,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn FreeConsole() -> i32;
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
        fn CreateMutexW(
            lp_mutex_attributes: *const c_void,
            b_initial_owner: i32,
            lp_name: *const u16,
        ) -> *mut c_void;
        fn GetLastError() -> u32;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const u8) -> *const c_void;
        fn OpenProcess(
            dw_desired_access: u32,
            b_inherit_handle: i32,
            dw_process_id: u32,
        ) -> *mut c_void;
        fn CloseHandle(h_object: *mut c_void) -> i32;
        fn QueryFullProcessImageNameW(
            h_process: *mut c_void,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> i32;
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
        fn GlobalLock(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
        fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    #[link(name = "winhttp")]
    extern "system" {
        fn WinHttpOpen(
            psz_agent_w: *const u16,
            dw_access_type: u32,
            psz_proxy_w: *const u16,
            psz_proxy_bypass_w: *const u16,
            dw_flags: u32,
        ) -> *mut c_void;
        fn WinHttpConnect(
            h_session: *mut c_void,
            pswz_server_name: *const u16,
            n_server_port: u16,
            dw_reserved: u32,
        ) -> *mut c_void;
        fn WinHttpOpenRequest(
            h_connect: *mut c_void,
            pwsz_verb: *const u16,
            pwsz_object_name: *const u16,
            pwsz_version: *const u16,
            pwsz_referrer: *const u16,
            ppwsz_accept_types: *const *const u16,
            dw_flags: u32,
        ) -> *mut c_void;
        fn WinHttpSetTimeouts(
            h_internet: *mut c_void,
            n_resolve_timeout: i32,
            n_connect_timeout: i32,
            n_send_timeout: i32,
            n_receive_timeout: i32,
        ) -> i32;
        fn WinHttpSendRequest(
            h_request: *mut c_void,
            lpsz_headers: *const u16,
            dw_headers_length: u32,
            lp_optional: *const c_void,
            dw_optional_length: u32,
            dw_total_length: u32,
            dw_context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(h_request: *mut c_void, lp_reserved: *mut c_void) -> i32;
        fn WinHttpReadData(
            h_request: *mut c_void,
            lp_buffer: *mut c_void,
            dw_number_of_bytes_to_read: u32,
            lpdw_number_of_bytes_read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(h_internet: *mut c_void) -> i32;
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
        fn GetMessageW(lp_msg: *mut MSG, h_wnd: *mut c_void, min: u32, max: u32) -> i32;
        fn TranslateMessage(lp_msg: *const MSG) -> i32;
        fn DispatchMessageW(lp_msg: *const MSG) -> isize;
        fn PostQuitMessage(n_exit_code: i32);
        fn PostMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn RegisterWindowMessageW(lp_string: *const u16) -> u32;
        fn SetProcessDPIAware() -> i32;
        fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> *mut c_void;
        fn DestroyWindow(h_wnd: *mut c_void) -> i32;
        fn SetWindowsHookExW(
            id_hook: i32,
            lpfn: unsafe extern "system" fn(i32, usize, isize) -> isize,
            hmod: *mut c_void,
            dw_thread_id: u32,
        ) -> *mut c_void;
        fn UnhookWindowsHookEx(hhk: *mut c_void) -> i32;
        fn CallNextHookEx(hhk: *mut c_void, n_code: i32, w_param: usize, l_param: isize) -> isize;
        fn SendInput(c_inputs: u32, p_inputs: *const INPUT, cb_size: i32) -> u32;
        fn GetAsyncKeyState(v_key: i32) -> i16;
        fn GetKeyState(n_virt_key: i32) -> i16;
        fn GetKeyboardLayout(id_thread: u32) -> *mut c_void;
        fn ToUnicodeEx(
            w_virt_key: u32,
            w_scan_code: u32,
            lp_key_state: *const u8,
            pwsz_buff: *mut u16,
            cch_buff: i32,
            w_flags: u32,
            dwhkl: *mut c_void,
        ) -> i32;
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn OpenClipboard(h_wnd_new_owner: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
        fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
        fn RegisterClipboardFormatW(lpsz_format: *const u16) -> u32;
        fn SendMessageTimeoutW(
            h_wnd: *mut c_void,
            msg: u32,
            w_param: usize,
            l_param: isize,
            fu_flags: u32,
            u_timeout: u32,
            lpdw_result: *mut usize,
        ) -> isize;
        fn GetForegroundWindow() -> *mut c_void;
        fn ChangeWindowMessageFilterEx(
            h_wnd: *mut c_void,
            message: u32,
            action: u32,
            p_change: *mut c_void,
        ) -> i32;
        fn GetLastInputInfo(plii: *mut LASTINPUTINFO) -> i32;
        fn SetTimer(
            h_wnd: *mut c_void,
            id_event: usize,
            elapse_ms: u32,
            timer_fn: Option<unsafe extern "system" fn(*mut c_void, u32, usize, u32)>,
        ) -> usize;
        fn SetWinEventHook(
            event_min: u32,
            event_max: u32,
            hmod: *mut c_void,
            callback: unsafe extern "system" fn(*mut c_void, u32, *mut c_void, i32, i32, u32, u32),
            id_process: u32,
            id_thread: u32,
            flags: u32,
        ) -> *mut c_void;
        fn UnhookWinEvent(hook: *mut c_void) -> i32;
        fn GetClassNameW(h_wnd: *mut c_void, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowThreadProcessId(h_wnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
        fn GetCursorPos(lp_point: *mut POINT) -> i32;
        fn SetForegroundWindow(h_wnd: *mut c_void) -> i32;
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
        fn LoadImageW(
            h_inst: *mut c_void,
            name: *const u16,
            r#type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> *mut c_void;
        fn LoadIconW(h_inst: *mut c_void, lp_icon_name: *const u16) -> *mut c_void;
        fn CreateIconIndirect(piconinfo: *const ICONINFO) -> *mut c_void;
        fn DestroyIcon(h_icon: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateBitmap(
            n_width: i32,
            n_height: i32,
            n_planes: u32,
            n_bit_count: u32,
            lp_bits: *const c_void,
        ) -> *mut c_void;
        fn DeleteObject(ho: *mut c_void) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NOTIFYICONDATAW) -> i32;
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    #[repr(C)]
    struct LASTINPUTINFO {
        cb_size: u32,
        dw_time: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount() -> u32;
        fn GlobalSize(h_mem: *mut c_void) -> usize;
    }

    struct HostState {
        session: WinSession,
        current_cfg: LayoutConfig,
        vietnamese_enabled: bool,
        method: InputMethod,
        toggle_hotkey: ToggleHotkey,
        fix_autocomplete: bool,
        /// Đang để tiếng Anh vẫn phải thay từ tắt.
        macros_in_english: bool,
        hwnd: *mut c_void,
        hicon_v: *mut c_void,
        hicon_e: *mut c_void,
        last_fg_hwnd: u64,
        last_proc_name: String,
        /// Trạng thái của app chưa được nhớ riêng.
        default_enabled: bool,
        last_fg_is_browser: bool,
        last_fg_title: String,
        last_title_check_ms: u32,
        last_fg_remote: bool,
        title_is_listed_host: bool,
        title_hints_remote: bool,
        last_page_check_ms: u32,
        remote_hosts: Vec<String>,
        last_fg_bypassed: bool,
        bypass_apps: Vec<String>,
        last_key_time: u32,
        key_is_down: [bool; 256],
        held_key: core_ime::HeldKey,
        pending_ctrl_shift: bool,
        per_app_enabled: BTreeMap<String, bool>,
    }

    fn is_ctrl_or_shift_vk(vk: u32) -> bool {
        matches!(
            vk,
            VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL | 0x10 | 0x11
        )
    }

    thread_local! {
        static HOST: RefCell<Option<HostState>> = const { RefCell::new(None) };
    }

    struct LoadedWinConfig {
        cfg: LayoutConfig,
        toggle_hotkey: ToggleHotkey,
        fix_autocomplete: bool,
        macros_in_english: bool,
        macros: BTreeMap<String, String>,
        bypass_apps: Vec<String>,
        remote_hosts: Vec<String>,
    }

    fn win_config_path() -> Option<std::path::PathBuf> {
        std::env::var("APPDATA")
            .ok()
            .map(|a| std::path::PathBuf::from(a).join("EV").join("config.json"))
    }

    /// Unified loader backed by `envi_runtime` for `%APPDATA%\EV\config.json` (with `.json.bak` recovery).
    fn load_windows_config() -> LoadedWinConfig {
        let mut cfg = core_ime::HardwareTuning::detect().apply_to_config(LayoutConfig::default());
        let rt = win_config_path()
            .map(|p| win32_secret::load(&p))
            .unwrap_or_default();
        QUIT_RIVALS.store(rt.quit_rivals, Ordering::Relaxed);
        TOGGLE_SOUND.store(rt.toggle_sound, Ordering::Relaxed);
        settings::use_language(rt.ui_language);
        rt.apply_engine_settings(&mut cfg);
        LoadedWinConfig {
            cfg,
            toggle_hotkey: rt.toggle_hotkey,
            fix_autocomplete: rt.fix_autocomplete,
            macros_in_english: rt.expands_macros_in_english(),
            // Macros stay saved in `config.json` when disabled; only the engine dictionary is cleared.
            macros: if rt.macro_enabled {
                rt.macros
            } else {
                BTreeMap::new()
            },
            bypass_apps: rt.bypass_apps,
            remote_hosts: rt.remote_hosts,
        }
    }

    fn convert_clipboard_charset(hwnd: *mut c_void, mode: u8) {
        // SAFETY: Standard Win32 clipboard lock/unlock lifecycle guarded against null handles.
        unsafe {
            if OpenClipboard(hwnd) == 0 {
                return;
            }
            let h_data = GetClipboardData(CF_UNICODETEXT);
            let mut input_text = String::new();
            let mut too_large = false;
            const MAX_CLIP_U16: usize = 2_000_000;
            if !h_data.is_null() {
                let raw_bytes = GlobalSize(h_data);
                let max_u16 = (raw_bytes / size_of::<u16>()).min(MAX_CLIP_U16);
                let ptr_u16 = GlobalLock(h_data).cast::<u16>();
                if !ptr_u16.is_null() {
                    let mut len = 0usize;
                    while len < max_u16 && *ptr_u16.add(len) != 0 {
                        len += 1;
                    }
                    if len == MAX_CLIP_U16
                        && max_u16 == MAX_CLIP_U16
                        && raw_bytes / size_of::<u16>() > MAX_CLIP_U16
                        && *ptr_u16.add(len) != 0
                    {
                        too_large = true;
                    } else {
                        let slice = std::slice::from_raw_parts(ptr_u16, len);
                        input_text = String::from_utf16_lossy(slice);
                    }
                    let _ = GlobalUnlock(h_data);
                }
            }
            if too_large {
                let _ = CloseClipboard();
                show_balloon(
                    hwnd,
                    "EnVi",
                    tr(
                        "Văn bản trong Clipboard vượt quá 2 triệu ký tự, đã giữ nguyên.",
                        "The copied text is over 2 million characters, so it was left unchanged.",
                    ),
                );
                return;
            }
            let mut converted_ok = false;
            if !input_text.is_empty() {
                let converted = core_ime::transform_vietnamese_text(&input_text, mode);
                let wide: Vec<u16> = converted.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = wide.len() * size_of::<u16>();
                let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
                if !h_mem.is_null() {
                    let dst = GlobalLock(h_mem).cast::<u16>();
                    if !dst.is_null() {
                        ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                        let _ = GlobalUnlock(h_mem);
                        let _ = EmptyClipboard();
                        if SetClipboardData(CF_UNICODETEXT, h_mem).is_null() {
                            let _ = GlobalFree(h_mem);
                        } else {
                            // Prevent converted text from polluting Windows Clipboard History (Win+V) & Cloud sync.
                            for fmt_name in [
                                "ExcludeClipboardContentFromMonitorProcessing",
                                "CanIncludeInClipboardHistory",
                            ] {
                                let w_fmt = to_wide_null(fmt_name);
                                let fmt_id = RegisterClipboardFormatW(w_fmt.as_ptr());
                                if fmt_id != 0 {
                                    let h_flag = GlobalAlloc(GMEM_MOVEABLE, 4);
                                    if !h_flag.is_null() {
                                        let p = GlobalLock(h_flag).cast::<u32>();
                                        if !p.is_null() {
                                            *p = 0;
                                            let _ = GlobalUnlock(h_flag);
                                            if SetClipboardData(fmt_id, h_flag).is_null() {
                                                let _ = GlobalFree(h_flag);
                                            }
                                        } else {
                                            let _ = GlobalFree(h_flag);
                                        }
                                    }
                                }
                            }
                            converted_ok = true;
                        }
                    } else {
                        let _ = GlobalFree(h_mem);
                    }
                }
            }
            let _ = CloseClipboard();
            tell(if converted_ok {
                tr(
                    "Đã chuyển chữ đã chép. Bấm Ctrl + V để dán.",
                    "Copied text converted. Press Ctrl + V to paste.",
                )
            } else {
                tr(
                    "Clipboard không có chữ để chuyển",
                    "Clipboard has no text to convert",
                )
            });
        }
    }

    // ---------------------------------------------------------------------------------------
    // Quiet one-click updater: silent background check -> shows only the `⬆ Cập nhật` row in
    // the tray menu (zero balloons, zero popups) -> clicking it downloads `EnVi-Setup.exe`,
    // verifies SHA-256 against `SHA256SUMS.txt`, and runs the installer silently with admin
    // rights (no prompt when EnVi already runs elevated via `EnVi-AutoStart`).
    // ---------------------------------------------------------------------------------------

    const NIF_INFO: u32 = 0x0000_0010;
    const NIIF_INFO: u32 = 0x0000_0001;

    static TRAY_HWND_G: AtomicUsize = AtomicUsize::new(0);
    static UPDATE_TAG: Mutex<String> = Mutex::new(String::new());
    static UPDATE_BUSY: AtomicU32 = AtomicU32::new(0);
    #[repr(C)]
    struct NOTIFYICONDATAW_INFO {
        cb_size: u32,
        h_wnd: *mut c_void,
        u_id: u32,
        u_flags: u32,
        u_callback_message: u32,
        h_icon: *mut c_void,
        sz_tip: [u16; 128],
        dw_state: u32,
        dw_state_mask: u32,
        sz_info: [u16; 256],
        u_version: u32,
        sz_info_title: [u16; 64],
        dw_info_flags: u32,
    }

    fn show_balloon(hwnd: *mut c_void, title: &str, text: &str) {
        let mut nid = NOTIFYICONDATAW_INFO {
            cb_size: size_of::<NOTIFYICONDATAW_INFO>() as u32,
            h_wnd: hwnd,
            u_id: 1,
            u_flags: NIF_INFO,
            u_callback_message: WM_TRAYICON,
            h_icon: ptr::null_mut(),
            sz_tip: [0; 128],
            dw_state: 0,
            dw_state_mask: 0,
            sz_info: [0; 256],
            u_version: 10_000,
            sz_info_title: [0; 64],
            dw_info_flags: NIIF_INFO,
        };
        for (dst, src) in nid.sz_info.iter_mut().take(255).zip(text.encode_utf16()) {
            *dst = src;
        }
        for (dst, src) in nid
            .sz_info_title
            .iter_mut()
            .take(63)
            .zip(title.encode_utf16())
        {
            *dst = src;
        }
        // SAFETY: `nid` is a fully initialized NOTIFYICONDATAW (V2 layout) for our tray icon.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, (&nid as *const NOTIFYICONDATAW_INFO).cast());
        }
    }

    fn pending_update_tag() -> String {
        UPDATE_TAG.lock().map(|t| t.clone()).unwrap_or_default()
    }

    fn run_powershell(script: &str) -> Result<String, String> {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("không chạy được powershell.exe: {e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        if out.status.success() {
            Ok(stdout)
        } else {
            let err: String = String::from_utf8_lossy(&out.stderr)
                .chars()
                .take(300)
                .collect();
            Err(err.replace(['\r', '\n'], " ").trim().to_owned())
        }
    }

    fn write_update_log(line: &str) {
        if let Some(dir) = win_config_path().as_ref().and_then(|p| p.parent()) {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let _ = std::fs::write(
                dir.join("update.log"),
                format!("unix={secs} EnVi v{} {line}\n", env!("CARGO_PKG_VERSION")),
            );
        }
    }

    /// Lightweight native WinHTTP HTTPS GET (zero `powershell.exe` / .NET CLR overhead, <0.2 MB RAM).
    fn winhttp_get_https(host: &str, path: &str, max_bytes: usize) -> Result<String, String> {
        const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
        const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
        const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
        let agent = to_wide_null("EnVi-Updater/1.0");
        let w_host = to_wide_null(host);
        let w_verb = to_wide_null("GET");
        let w_path = to_wide_null(path);
        // SAFETY: All WinHTTP handles are null-checked and closed deterministically before return.
        unsafe {
            let h_sess = WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                ptr::null(),
                ptr::null(),
                0,
            );
            if h_sess.is_null() {
                return Err("WinHttpOpen failed".to_owned());
            }
            let _ = WinHttpSetTimeouts(h_sess, 10_000, 10_000, 10_000, 15_000);
            let h_conn = WinHttpConnect(h_sess, w_host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0);
            if h_conn.is_null() {
                let _ = WinHttpCloseHandle(h_sess);
                return Err("WinHttpConnect failed".to_owned());
            }
            let h_req = WinHttpOpenRequest(
                h_conn,
                w_verb.as_ptr(),
                w_path.as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            );
            if h_req.is_null() {
                let _ = WinHttpCloseHandle(h_conn);
                let _ = WinHttpCloseHandle(h_sess);
                return Err("WinHttpOpenRequest failed".to_owned());
            }
            let ok = WinHttpSendRequest(h_req, ptr::null(), 0, ptr::null(), 0, 0, 0) != 0
                && WinHttpReceiveResponse(h_req, ptr::null_mut()) != 0;
            let mut out = Vec::with_capacity(4096);
            if ok {
                let mut chunk = [0u8; 4096];
                loop {
                    let mut read: u32 = 0;
                    if WinHttpReadData(
                        h_req,
                        chunk.as_mut_ptr().cast::<c_void>(),
                        chunk.len() as u32,
                        &mut read,
                    ) == 0
                        || read == 0
                    {
                        break;
                    }
                    let take = (read as usize).min(max_bytes.saturating_sub(out.len()));
                    out.extend_from_slice(&chunk[..take]);
                    if out.len() >= max_bytes {
                        break;
                    }
                }
            }
            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_conn);
            let _ = WinHttpCloseHandle(h_sess);
            if !ok {
                return Err("WinHttp request failed".to_owned());
            }
            Ok(String::from_utf8_lossy(&out).into_owned())
        }
    }

    fn extract_json_tag_name(body: &str) -> String {
        let Some(pos) = body.find("\"tag_name\"") else {
            return String::new();
        };
        let rest = &body[pos + "\"tag_name\"".len()..];
        let Some(colon) = rest.find(':') else {
            return String::new();
        };
        let after_colon = rest[colon + 1..].trim_start();
        let Some(stripped) = after_colon.strip_prefix('"') else {
            return String::new();
        };
        let Some(end) = stripped.find('"') else {
            return String::new();
        };
        stripped[..end].trim().to_owned()
    }

    /// Query GitHub for the latest release via native `winhttp.dll` (zero `powershell.exe` spawn).
    /// Only reports tags that actually ship `EnVi-Setup.exe`.
    fn check_for_update(manual: bool) {
        match winhttp_get_https(
            "api.github.com",
            "/repos/npst6/EnVi/releases/latest",
            256 * 1024,
        ) {
            Ok(body) => {
                let tag = extract_json_tag_name(&body);
                // Chưa có chữ ký thì chưa mời cập nhật.
                let has_setup =
                    body.contains("\"EnVi-Setup.exe\"") && body.contains("\"SHA256SUMS.sig\"");
                if has_setup
                    && envi_runtime::parse_semver_tag(&tag).is_some()
                    && envi_runtime::is_newer_version(&tag, env!("CARGO_PKG_VERSION"))
                {
                    if let Ok(mut t) = UPDATE_TAG.lock() {
                        *t = tag.clone();
                    }
                    write_update_log(&format!("có bản mới {tag}"));
                    if manual {
                        start_update_install(false);
                    }
                } else {
                    write_update_log("đang ở bản mới nhất");
                    if manual {
                        tell(tr("Đang ở bản mới nhất", "Up to date"));
                    }
                }
            }
            Err(e) => {
                write_update_log(&format!("LỖI kiểm tra: {e}"));
                if manual {
                    tell(tr(
                        "Không kiểm tra được bản mới. Hãy xem lại kết nối mạng.",
                        "Could not check for updates. Check your network connection.",
                    ));
                }
            }
        }
    }

    fn spawn_update_checker() {
        // Clean up any leftover installer folders from previous updates on startup.
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let upd_root = std::path::PathBuf::from(local_app)
                .join("EnVi")
                .join("updates");
            let _ = std::fs::remove_dir_all(upd_root);
        }
        let _ = std::thread::Builder::new()
            .name("envi-update-check".to_owned())
            .spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(5));
                loop {
                    if UPDATE_BUSY.load(Ordering::Relaxed) == 0 {
                        check_for_update(false);
                    }
                    // Tự cài, không hỏi (anh Tùng chốt 25/12/2026). Chưa có quyền quản trị thì Windows sẽ bật
                    // hộp hỏi, nên để người dùng tự bấm trong menu.
                    if !pending_update_tag().is_empty() && settings::is_admin() {
                        while idle_ms() < 30_000 {
                            std::thread::sleep(std::time::Duration::from_secs(10));
                        }
                        start_update_install(true);
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1_800));
                }
            });
    }

    /// Báo ở khay; gọi được từ luồng nền.
    fn notify(text: &str) {
        let tray = TRAY_HWND_G.load(Ordering::Acquire) as *mut c_void;
        if !tray.is_null() {
            show_balloon(tray, "EnVi", text);
        }
    }

    /// Trả lời thao tác của người dùng: cửa sổ Cài đặt đang mở thì hiện ngay ở đó.
    fn tell(text: &str) {
        if !settings::show_status(text) {
            notify(text);
        }
    }

    fn spawn_manual_check() {
        let _ = std::thread::Builder::new()
            .name("envi-update-check-now".to_owned())
            .spawn(|| check_for_update(true));
    }

    /// Đọc SHA256SUMS và chữ ký vừa tải, đối chiếu với mã băm bộ cài.
    fn installer_is_signed(tag: &str, exe: &str, sha: &str) -> bool {
        let Some(dir) = std::path::Path::new(exe).parent() else {
            return false;
        };
        let (Ok(sums), Ok(sig)) = (
            std::fs::read(dir.join("SHA256SUMS.txt")),
            std::fs::read(dir.join("SHA256SUMS.sig")),
        ) else {
            return false;
        };
        envi_runtime::verify_update(
            &envi_runtime::UPDATE_PUBLIC_KEY,
            tag,
            &sums,
            &sig,
            "EnVi-Setup.exe",
            sha,
        )
    }

    /// Thời gian từ lần bấm phím hay chuột gần nhất.
    fn idle_ms() -> u32 {
        let mut info = LASTINPUTINFO {
            cb_size: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dw_time: 0,
        };
        // SAFETY: info là con trỏ ra hợp lệ, cb_size đúng kích thước; GetTickCount không nhận tham số.
        unsafe {
            if GetLastInputInfo(&mut info) == 0 {
                return 0;
            }
            GetTickCount().wrapping_sub(info.dw_time)
        }
    }

    /// Tải, kiểm chữ ký rồi chạy bộ cài. `quiet`: máy tự làm nên hỏng thì chỉ ghi nhật ký.
    fn start_update_install(quiet: bool) {
        let tag = pending_update_tag();
        if envi_runtime::parse_semver_tag(&tag).is_none() {
            spawn_manual_check();
            return;
        }
        if UPDATE_BUSY.swap(1, Ordering::Relaxed) != 0 {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("envi-update-install".to_owned())
            .spawn(move || {
                let notify = |text: &str| {
                    if !quiet {
                        notify(text);
                    }
                };
                // `tag` is validated by `parse_semver_tag` (digits + dots only) before embedding.
                let script = format!(
                    "$ErrorActionPreference='Stop';$ProgressPreference='SilentlyContinue';\
                    [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12;\
                    $b='https://github.com/npst6/EnVi/releases/download/{tag}';\
                    $g=[guid]::NewGuid().ToString('N');\
                    $d=Join-Path $env:ProgramFiles \"EnVi\\updates\\$g\";\
                    try {{ New-Item -ItemType Directory -Force -Path $d | Out-Null }} catch {{\
                    $d=Join-Path $env:LOCALAPPDATA \"EnVi\\updates\\$g\";\
                    New-Item -ItemType Directory -Force -Path $d | Out-Null }};\
                    $exe=Join-Path $d 'EnVi-Setup.exe';$sums=Join-Path $d 'SHA256SUMS.txt';\
                    Invoke-WebRequest -UseBasicParsing -Uri \"$b/EnVi-Setup.exe\" -OutFile $exe -TimeoutSec 45;\
                    Invoke-WebRequest -UseBasicParsing -Uri \"$b/SHA256SUMS.txt\" -OutFile $sums -TimeoutSec 20;\
                    Invoke-WebRequest -UseBasicParsing -Uri \"$b/SHA256SUMS.sig\" -OutFile (Join-Path $d 'SHA256SUMS.sig') -TimeoutSec 20;\
                    Write-Output ('SHA=' + (Get-FileHash -Algorithm SHA256 $exe).Hash);\
                    Write-Output ('OK=' + $exe)"
                );
                let result = run_powershell(&script).and_then(|out| {
                    let value = |key| {
                        out.lines()
                            .find_map(|l| l.strip_prefix(key))
                            .map(|v| v.trim().to_owned())
                            .ok_or_else(|| {
                                tr("không tải được bộ cài", "the installer did not download")
                                    .to_owned()
                            })
                    };
                    let (exe, sha) = (value("OK=")?, value("SHA=")?);
                    if installer_is_signed(&tag, &exe, &sha) {
                        Ok(exe)
                    } else {
                        Err(tr(
                            "chữ ký không hợp lệ, không cài",
                            "invalid signature, not installed",
                        )
                        .to_owned())
                    }
                });
                match result {
                    Ok(exe) => {
                        write_update_log(&format!("đã tải & xác thực {tag}, chạy bộ cài"));
                        let verb = to_wide_null("runas");
                        let file = to_wide_null(&exe);
                        let params = to_wide_null("/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-");
                        // SAFETY: NUL-terminated wide strings live across `ShellExecuteW`.
                        // `runas` shows no prompt when EnVi already runs elevated.
                        let rc = unsafe {
                            ShellExecuteW(
                                ptr::null_mut(),
                                verb.as_ptr(),
                                file.as_ptr(),
                                params.as_ptr(),
                                ptr::null(),
                                0,
                            )
                        };
                        if rc <= 32 {
                            UPDATE_BUSY.store(0, Ordering::Relaxed);
                            write_update_log("người dùng hủy UAC hoặc không chạy được bộ cài");
                            notify(tr(
                                "Chưa cập nhật: bộ cài không được chạy.",
                                "Not updated: the installer was not started.",
                            ));
                        } else {
                            // Safety valve: if the external installer fails or is cancelled without
                            // replacing us, unlock `UPDATE_BUSY` after 60s so updates never stay wedged.
                            std::thread::sleep(std::time::Duration::from_secs(60));
                            UPDATE_BUSY.store(0, Ordering::Relaxed);
                        }
                    }
                    Err(e) => {
                        UPDATE_BUSY.store(0, Ordering::Relaxed);
                        write_update_log(&format!("LỖI cập nhật {tag}: {e}"));
                        notify(&format!("{}: {e}.", tr("Chưa cập nhật được", "Update failed")));
                    }
                }
            });
    }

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

    fn update_tray_tip(state: &HostState) {
        let mut nid = NOTIFYICONDATAW {
            cb_size: size_of::<NOTIFYICONDATAW>() as u32,
            h_wnd: state.hwnd,
            u_id: 1,
            u_flags: NIF_TIP | NIF_ICON,
            u_callback_message: WM_TRAYICON,
            h_icon: if state.vietnamese_enabled {
                state.hicon_v
            } else {
                state.hicon_e
            },
            sz_tip: [0; 128],
        };
        let label = tray_tip_text(state.vietnamese_enabled, state.toggle_hotkey);
        fill_tip(&mut nid.sz_tip, &label);
        // SAFETY: `nid` is a valid initialized `NOTIFYICONDATAW` for `state.hwnd`.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn foreground_window_title(hwnd: *mut c_void) -> String {
        if hwnd.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 256];
        let mut copied: usize = 0;
        // SAFETY: Strictly bounded 15ms `SMTO_ABORTIFHUNG` query so a hung browser window can
        // NEVER stall `WH_KEYBOARD_LL` past Windows' 300ms `LowLevelHooksTimeout`.
        let ok = unsafe {
            SendMessageTimeoutW(
                hwnd,
                WM_GETTEXT,
                buf.len(),
                buf.as_mut_ptr() as isize,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                15,
                &mut copied,
            )
        };
        if ok != 0 && copied > 0 {
            let n = copied.min(buf.len() - 1);
            String::from_utf16_lossy(&buf[..n])
        } else {
            String::new()
        }
    }

    fn is_browser_process(proc_name: &str) -> bool {
        let lower = proc_name.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "chrome.exe"
                | "msedge.exe"
                | "brave.exe"
                | "firefox.exe"
                | "opera.exe"
                | "vivaldi.exe"
                | "arc.exe"
                | "coccoc.exe"
        )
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
            let mut buf = [0u16; 260];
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
        // Stack-allocated fast path for normal words (<= 64 INPUT events, 0 heap allocation!),
        // falling back to Vec only for long multi-line macros.
        let need = (backspaces + text.encode_utf16().count()) * 2 + 10;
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
        let use_stack = need <= 64;
        let mut push_in = |inp: INPUT| {
            if use_stack && stack_len < 64 {
                stack_buf[stack_len] = inp;
                stack_len += 1;
            } else {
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
                        let fix_ac = st.fix_autocomplete
                            && st.last_fg_is_browser
                            && !st.last_fg_remote
                            && backspaces > 0;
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
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let (enabled, method, hk) = HOST.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|s| (s.vietnamese_enabled, s.method, s.toggle_hotkey))
                .unwrap_or((true, InputMethod::Telex, ToggleHotkey::CtrlShift))
        });

        let upd_tag = pending_update_tag();
        if !upd_tag.is_empty() {
            let busy = UPDATE_BUSY.load(Ordering::Relaxed) != 0;
            let lbl_upd = to_wide_null(&if busy {
                format!("{} {upd_tag}…", tr("Đang cập nhật lên", "Updating to"))
            } else {
                format!("⬆ {} {upd_tag}", tr("Cập nhật lên", "Update to"))
            });
            let _ = AppendMenuW(menu, MF_STRING, IDM_UPDATE_NOW, lbl_upd.as_ptr());
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        }

        let lbl_toggle = to_wide_null(&if enabled {
            format!(
                "{}  ({})",
                tr("Tiếng Việt [V]", "Vietnamese [V]"),
                hk.label()
            )
        } else {
            format!("{}  ({})", tr("Tiếng Anh [E]", "English [E]"), hk.label())
        });
        let _ = AppendMenuW(
            menu,
            MF_STRING | if enabled { MF_CHECKED } else { 0 },
            IDM_TOGGLE,
            lbl_toggle.as_ptr(),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        // Compact "Kiểu gõ" submenu (matches macOS menu bar)
        let method_menu = CreatePopupMenu();
        if !method_menu.is_null() {
            for (id, name, m) in [
                (
                    IDM_TELEX,
                    tr("Telex (mở rộng)", "Telex (extended)"),
                    InputMethod::Telex,
                ),
                (IDM_VNI, "VNI", InputMethod::Vni),
                (IDM_VIQR, "VIQR", InputMethod::Viqr),
            ] {
                let w = to_wide_null(name);
                let _ = AppendMenuW(
                    method_menu,
                    MF_STRING | if method == m { MF_CHECKED } else { 0 },
                    id,
                    w.as_ptr(),
                );
            }
            let cur_method = match method {
                InputMethod::Vni => "VNI",
                InputMethod::Viqr => "VIQR",
                _ => "Telex",
            };
            let lbl_method =
                to_wide_null(&format!("{}: {cur_method}", tr("Kiểu gõ", "Input Method")));
            let _ = AppendMenuW(menu, MF_POPUP, method_menu as usize, lbl_method.as_ptr());
        }

        // Clipboard text toolkit submenu (100% parity with macOS)
        let clip_menu = CreatePopupMenu();
        if !clip_menu.is_null() {
            for (id, name) in [
                (IDM_CLIP_TCVN3, "Unicode → TCVN3 (ABC)"),
                (IDM_CLIP_TO_UNI, "TCVN3 (ABC) → Unicode"),
                (IDM_CLIP_VNI, "Unicode → VNI Windows"),
                (IDM_CLIP_VNI_TO_UNI, "VNI Windows → Unicode"),
            ] {
                let w = to_wide_null(name);
                let _ = AppendMenuW(clip_menu, MF_STRING, id, w.as_ptr());
            }
            let _ = AppendMenuW(clip_menu, MF_SEPARATOR, 0, ptr::null());
            for (id, name) in [
                (
                    IDM_CLIP_STRIP,
                    tr("Loại bỏ dấu tiếng Việt", "Remove Vietnamese Tone Marks"),
                ),
                (IDM_CLIP_UPPER, tr("CHUYỂN SANG CHỮ HOA", "UPPERCASE")),
                (IDM_CLIP_LOWER, tr("chuyển sang chữ thường", "lowercase")),
                (
                    IDM_CLIP_TITLE,
                    tr("Viết Hoa Chữ Cái Đầu", "Capitalize Each Word"),
                ),
                (
                    IDM_CLIP_INVERT,
                    tr("Đảo chữ HOA ↔ thường", "Swap Upper ↔ Lower Case"),
                ),
            ] {
                let w = to_wide_null(name);
                let _ = AppendMenuW(clip_menu, MF_STRING, id, w.as_ptr());
            }
            let lbl_clip = to_wide_null(tr("Chuyển mã, đổi chữ", "Convert Copied Text"));
            let _ = AppendMenuW(menu, MF_POPUP, clip_menu as usize, lbl_clip.as_ptr());
        }

        let lbl_cfg = to_wide_null(tr("Cài đặt EnVi…", "EnVi Settings…"));
        let _ = AppendMenuW(menu, MF_STRING, IDM_SETTINGS, lbl_cfg.as_ptr());
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        let lbl_exit = to_wide_null(tr("Thoát EnVi", "Quit EnVi"));
        let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, lbl_exit.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, ptr::null());
        let _ = DestroyMenu(menu);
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
            if let Some(path) = win_config_path() {
                win32_secret::seal_old_file(&path);
                // Bộ cài luôn đăng ký tự khởi động: người dùng đã tắt thì cập nhật xong phải tắt lại.
                if !win32_secret::load(&path).launch_at_login {
                    crate::win32_startup::set_in_background(false);
                }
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

            let mut fallback_icon: *mut c_void = ptr::null_mut();
            let sm_cx = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let ico = dir.join("EnVi.ico");
                    if let Some(ico_str) = ico.to_str() {
                        let w_ico = to_wide_null(ico_str);
                        fallback_icon = LoadImageW(
                            ptr::null_mut(),
                            w_ico.as_ptr(),
                            IMAGE_ICON,
                            sm_cx,
                            sm_cx,
                            LR_LOADFROMFILE,
                        );
                    }
                }
            }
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
            // Background update check (20s after launch, then every 6h) -> tray balloon, 1-click install
            TRAY_HWND_G.store(hwnd as usize, Ordering::Relaxed);
            crate::win32_focus::start();
            spawn_update_checker();
            spawn_rival_watch();

            install_hooks();
            SetTimer(ptr::null_mut(), 0, 3_000, Some(hook_watchdog));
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
            if !mutex.is_null() {
                let _ = CloseHandle(mutex);
            }
        }
    }
}
