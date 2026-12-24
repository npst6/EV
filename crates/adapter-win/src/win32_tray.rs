// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Windows System Tray (`Shell_NotifyIconW`) + live `WH_KEYBOARD_LL` + `SendInput` Unicode host.
//!
//! All Win32 FFI calls are strictly isolated to `#[cfg(target_os = "windows")]` with `catch_unwind`
//! guards and clean teardown (`UnhookWindowsHookEx` + `Shell_NotifyIconW(NIM_DELETE)`).

#[cfg(not(target_os = "windows"))]
pub fn run_windows_tray_ime() {
    println!("EV tray host is only available on Windows.");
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
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

    use std::sync::Mutex;

    use ev_runtime::{
        generate_synthetic_nonce, host_from_browser_title, load_config_with_backup,
        save_config_atomic, title_matches_remote_host, ToggleHotkey,
    };
    use ime_protocol::{InputMethod, KeyModifiers, LayoutConfig};

    use crate::win_controller::{WinDirective, WinFocusInfo, WinKeyEvent, WinSession};

    /// Per-process random synthetic event nonce (initialized on startup via `ev_runtime`).
    static SYNTHETIC_TAG: AtomicUsize = AtomicUsize::new(0x4556_5253);
    /// Registered `TaskbarCreated` message ID so the V/E tray icon auto-recovers if Explorer restarts.
    static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

    fn synthetic_tag() -> usize {
        SYNTHETIC_TAG.load(Ordering::Relaxed)
    }
    const WH_KEYBOARD_LL: i32 = 13;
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
    const IDM_MARK_REMOTE: usize = 1013;
    const IDM_KEYLOG: usize = 1014;
    const IDM_UPDATE_NOW: usize = 1015;
    const IDM_CHECK_UPDATE: usize = 1016;
    const IDM_CLIP_VNI_TO_UNI: usize = 1017;
    const IDM_CLIP_STRIP: usize = 1018;
    const IDM_CLIP_UPPER: usize = 1019;
    const IDM_CLIP_LOWER: usize = 1020;
    const IDM_CLIP_TITLE: usize = 1021;
    const IDM_CLIP_INVERT: usize = 1022;
    const WM_TIMER: u32 = 0x0113;
    const KEYLOG_TIMER_ID: usize = 77;
    const KEYLOG_DURATION_MS: u32 = 120_000;

    /// Opt-in diagnostic key log (tray menu, 2 minutes): records raw hook data + decisions so a
    /// failing remote-desktop keystroke can be traced instead of guessed. Never active by default.
    static DIAG_UNTIL: AtomicU32 = AtomicU32::new(0);
    static DIAG_LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn diag_push(now: u32, line: impl FnOnce() -> String) {
        let until = DIAG_UNTIL.load(Ordering::Relaxed);
        if until == 0 || (until.wrapping_sub(now) as i32) <= 0 {
            return;
        }
        if let Ok(mut v) = DIAG_LINES.try_lock() {
            if v.len() < 5_000 {
                v.push(line());
            }
        }
    }
    const SW_SHOWNORMAL: i32 = 1;
    const SM_CXSMICON: i32 = 49;
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const KEYEVENTF_UNICODE: u32 = 0x0004;

    const VK_BACK: u16 = 0x08;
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
    const VK_Z: u16 = 0x5A;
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
        fn GetTickCount() -> u32;
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> *mut c_void;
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
        fn IsDialogMessageW(h_dlg: *mut c_void, lp_msg: *mut MSG) -> i32;
        fn SetTimer(
            h_wnd: *mut c_void,
            id_event: usize,
            u_elapse: u32,
            lp_timer_func: *const c_void,
        ) -> usize;
        fn KillTimer(h_wnd: *mut c_void, id_event: usize) -> i32;
        fn MessageBoxW(
            h_wnd: *mut c_void,
            lp_text: *const u16,
            lp_caption: *const u16,
            u_type: u32,
        ) -> i32;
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
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowTextW(h_wnd: *mut c_void, lp_string: *mut u16, n_max_count: i32) -> i32;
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

    struct HostState {
        session: WinSession,
        current_cfg: LayoutConfig,
        vietnamese_enabled: bool,
        method: InputMethod,
        toggle_hotkey: ToggleHotkey,
        fix_autocomplete: bool,
        hwnd: *mut c_void,
        hicon_v: *mut c_void,
        hicon_e: *mut c_void,
        last_fg_hwnd: u64,
        last_fg_hkl: *mut c_void,
        last_proc_name: String,
        last_fg_is_browser: bool,
        last_fg_title: String,
        last_title_check_ms: u32,
        last_remote_seen_ms: u32,
        auto_remote_hosts: Vec<String>,
        last_fg_remote: bool,
        last_browser_title: String,
        remote_hosts: Vec<String>,
        last_fg_bypassed: bool,
        bypass_apps: Vec<String>,
        last_vk: u32,
        last_key_time: u32,
        key_is_down: [bool; 256],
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
        enabled: bool,
        toggle_hotkey: ToggleHotkey,
        fix_autocomplete: bool,
        macros: BTreeMap<String, String>,
        bypass_apps: Vec<String>,
        remote_hosts: Vec<String>,
    }

    fn win_config_path() -> Option<std::path::PathBuf> {
        std::env::var("APPDATA")
            .ok()
            .map(|a| std::path::PathBuf::from(a).join("EV").join("config.json"))
    }

    /// Unified loader backed by `ev_runtime` for `%APPDATA%\EV\config.json` (with `.json.bak` recovery).
    fn load_windows_config() -> LoadedWinConfig {
        let mut cfg = core_ime::HardwareTuning::detect().apply_to_config(LayoutConfig::default());
        let rt = win_config_path()
            .map(|p| load_config_with_backup(&p))
            .unwrap_or_default();
        cfg.method = rt.engine.method;
        cfg.tone_placement = rt.engine.tone_placement;
        cfg.smart_restore = rt.engine.smart_restore;
        cfg.auto_correct = rt.engine.auto_correct;
        cfg.remote_policy = rt.engine.remote_policy;
        cfg.w_standalone_u_horn = rt.engine.w_standalone_u_horn;
        LoadedWinConfig {
            cfg,
            enabled: rt.vietnamese_enabled,
            toggle_hotkey: rt.toggle_hotkey,
            fix_autocomplete: rt.fix_autocomplete,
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
                let ptr_u16 = GlobalLock(h_data).cast::<u16>();
                if !ptr_u16.is_null() {
                    let mut len = 0usize;
                    while len < MAX_CLIP_U16 && *ptr_u16.add(len) != 0 {
                        len += 1;
                    }
                    if len == MAX_CLIP_U16 && *ptr_u16.add(len) != 0 {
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
                    "VnKey",
                    "Văn bản trong Clipboard vượt quá 2 triệu ký tự — đã giữ nguyên để tránh cắt cụt.",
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
                            converted_ok = true;
                        }
                    } else {
                        let _ = GlobalFree(h_mem);
                    }
                }
            }
            let _ = CloseClipboard();
            if converted_ok {
                show_balloon(
                    hwnd,
                    "VnKey",
                    "✓ Đã chuyển đổi văn bản trong Clipboard (Ctrl+V để dán).",
                );
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // Visible one-click updater: background check -> tray balloon + menu item -> one click
    // downloads `VnKey-Setup.exe`, verifies SHA-256 against `SHA256SUMS.txt`, then runs the
    // installer silently with admin rights (no prompt when VnKey already runs elevated via the
    // `VnKey-AutoStart` highest-privilege task; one UAC "Yes" otherwise).
    // ---------------------------------------------------------------------------------------

    const WM_UPDATE_EVENT: u32 = WM_USER + 20;
    const NIN_BALLOONUSERCLICK: usize = 0x0405;
    const NIF_INFO: u32 = 0x0000_0010;
    const NIIF_INFO: u32 = 0x0000_0001;
    const UPD_AVAILABLE: usize = 1;
    const UPD_UP_TO_DATE: usize = 2;
    const UPD_FAILED: usize = 3;
    const UPD_INSTALLING: usize = 4;

    static TRAY_HWND_G: AtomicUsize = AtomicUsize::new(0);
    static UPDATE_TAG: Mutex<String> = Mutex::new(String::new());
    static PROMPTED_TAG: Mutex<String> = Mutex::new(String::new());
    static UPDATE_MSG: Mutex<String> = Mutex::new(String::new());
    static UPDATE_BUSY: AtomicU32 = AtomicU32::new(0);
    static PROBED_TITLES: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());

    /// Off-thread zero-false-positive Chrome/Edge Omnibox + Document URL probe via Windows
    /// UIAutomation (`UIAutomationClient` + `UIAutomationTypes` — BOTH required on PS 5.1!).
    /// Checks BOTH `ControlType.Edit` (address bar) AND `ControlType.Document` (works even in
    /// Fullscreen and Chrome App/PWA mode where there is no address bar!).
    fn probe_browser_url_async(fg_hwnd: usize, tab_title: String, now_ms: u32) {
        let host = host_from_browser_title(&tab_title);
        if host.chars().count() < 2 || ev_runtime::is_generic_browser_title(&host) {
            return;
        }
        // Re-probe at most once every 10s per negative title (so a page still loading is retried).
        let should_probe = PROBED_TITLES
            .lock()
            .map(|mut map| {
                if let Some(&prev) = map.get(&host) {
                    if now_ms.wrapping_sub(prev) < 10_000 {
                        return false;
                    }
                }
                if map.len() >= 64 {
                    map.clear();
                }
                map.insert(host.clone(), now_ms);
                true
            })
            .unwrap_or(false);
        if !should_probe {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("vnkey-url-probe".to_owned())
            .spawn(move || {
                let ps = format!(
                    "$ErrorActionPreference='SilentlyContinue';\
                    Add-Type -AssemblyName UIAutomationClient;\
                    Add-Type -AssemblyName UIAutomationTypes;\
                    $el=[System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]::new({fg_hwnd}));\
                    if($el){{\
                      $cEdit=New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Edit);\
                      $cDoc=New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Document);\
                      $cond=New-Object System.Windows.Automation.OrCondition($cEdit,$cDoc);\
                      $nodes=$el.FindAll([System.Windows.Automation.TreeScope]::Descendants,$cond);\
                      foreach($n in $nodes){{\
                        $p=$null;\
                        if($n.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern,[ref]$p)){{\
                          $u=[string]$p.Current.Value;\
                          if($u -match 'remotedesktop\\.google|novnc|guacamole|parsec|kasm|meshcentral|windows365\\.microsoft|client\\.wvd\\.microsoft|rdweb|citrix|workspaces|pikvm|tinypilot|anydesk|teamviewer|rustdesk'){{ Write-Output 'REMOTE_URL_HIT'; break }}\
                        }}\
                      }}\
                    }}"
                );
                if let Ok(out) = run_powershell(&ps) {
                    if out.contains("REMOTE_URL_HIT") {
                        if let Some(path) = win_config_path() {
                            let mut rt = load_config_with_backup(&path);
                            if !rt.remote_hosts.iter().any(|h| same_host(h, &host)) {
                                rt.remote_hosts.push(host);
                                if save_config_atomic(&path, &rt).is_ok() {
                                    let tray = TRAY_HWND_G.load(Ordering::Relaxed) as *mut c_void;
                                    if !tray.is_null() {
                                        // SAFETY: Posting `IDM_RELOAD` to our live tray window.
                                        unsafe {
                                            let _ = PostMessageW(tray, WM_COMMAND, IDM_RELOAD, 0);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            });
    }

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

    fn post_update_event(kind: usize, msg: &str) {
        if let Ok(mut m) = UPDATE_MSG.lock() {
            *m = msg.to_owned();
        }
        let hwnd = TRAY_HWND_G.load(Ordering::Relaxed) as *mut c_void;
        if !hwnd.is_null() {
            // SAFETY: Posting to our own live tray window from a worker thread is thread-safe.
            unsafe {
                let _ = PostMessageW(hwnd, WM_UPDATE_EVENT, kind, 0);
            }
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
                format!("unix={secs} VnKey v{} {line}\n", env!("CARGO_PKG_VERSION")),
            );
        }
    }

    /// Query GitHub for the latest release; only reports tags that actually ship `VnKey-Setup.exe`.
    fn check_for_update(manual: bool) {
        let script = "$ProgressPreference='SilentlyContinue';\
            [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12;\
            $r=Invoke-RestMethod -Uri 'https://api.github.com/repos/npst6/VnKey/releases/latest' \
            -Headers @{'User-Agent'='VnKey-Updater'} -TimeoutSec 20;\
            $has=@($r.assets | Where-Object { $_.name -eq 'VnKey-Setup.exe' }).Count -gt 0;\
            Write-Output ('TAG=' + $r.tag_name + ';SETUP=' + $has)";
        match run_powershell(script) {
            Ok(out) => {
                let line = out.lines().find(|l| l.starts_with("TAG=")).unwrap_or("");
                let tag = line
                    .trim_start_matches("TAG=")
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                let has_setup = line.contains("SETUP=True");
                if has_setup
                    && ev_runtime::parse_semver_tag(&tag).is_some()
                    && ev_runtime::is_newer_version(&tag, env!("CARGO_PKG_VERSION"))
                {
                    if let Ok(mut t) = UPDATE_TAG.lock() {
                        *t = tag.clone();
                    }
                    write_update_log(&format!("có bản mới {tag}"));
                    post_update_event(UPD_AVAILABLE, &tag);
                } else {
                    write_update_log("đang ở bản mới nhất");
                    if manual {
                        post_update_event(UPD_UP_TO_DATE, "");
                    }
                }
            }
            Err(e) => {
                write_update_log(&format!("LỖI kiểm tra: {e}"));
                if manual {
                    post_update_event(UPD_FAILED, &format!("Không kiểm tra được cập nhật: {e}"));
                }
            }
        }
    }

    fn spawn_update_checker() {
        // Clean up any leftover installer folders from previous updates on startup.
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let upd_root = std::path::PathBuf::from(local_app)
                .join("VnKey")
                .join("updates");
            let _ = std::fs::remove_dir_all(upd_root);
        }
        let _ = std::thread::Builder::new()
            .name("vnkey-update-check".to_owned())
            .spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(20));
                loop {
                    let enabled =
                        win_config_path().map_or(true, |p| load_config_with_backup(&p).auto_update);
                    if enabled && pending_update_tag().is_empty() {
                        check_for_update(false);
                    }
                    std::thread::sleep(std::time::Duration::from_secs(21_600));
                }
            });
    }

    fn spawn_manual_check() {
        let _ = std::thread::Builder::new()
            .name("vnkey-update-check-now".to_owned())
            .spawn(|| check_for_update(true));
    }

    /// One click: download + verify SHA-256 + launch the installer silently with admin rights.
    fn start_update_install() {
        let tag = pending_update_tag();
        if ev_runtime::parse_semver_tag(&tag).is_none() {
            spawn_manual_check();
            return;
        }
        if UPDATE_BUSY.swap(1, Ordering::Relaxed) != 0 {
            return;
        }
        post_update_event(UPD_INSTALLING, &tag);
        let _ = std::thread::Builder::new()
            .name("vnkey-update-install".to_owned())
            .spawn(move || {
                // `tag` is validated by `parse_semver_tag` (digits + dots only) before embedding.
                let script = format!(
                    "$ErrorActionPreference='Stop';$ProgressPreference='SilentlyContinue';\
                    [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12;\
                    $b='https://github.com/npst6/VnKey/releases/download/{tag}';\
                    $g=[guid]::NewGuid().ToString('N');\
                    $d=Join-Path $env:LOCALAPPDATA \"VnKey\\updates\\$g\";\
                    New-Item -ItemType Directory -Force -Path $d | Out-Null;\
                    $exe=Join-Path $d 'VnKey-Setup.exe';$sums=Join-Path $d 'SHA256SUMS.txt';\
                    Invoke-WebRequest -UseBasicParsing -Uri \"$b/VnKey-Setup.exe\" -OutFile $exe -TimeoutSec 600;\
                    Invoke-WebRequest -UseBasicParsing -Uri \"$b/SHA256SUMS.txt\" -OutFile $sums -TimeoutSec 60;\
                    $line=Get-Content $sums | Where-Object {{ $_ -match '\\s\\*?VnKey-Setup\\.exe$' }} | Select-Object -First 1;\
                    $exp=($line -split '\\s+')[0];$act=(Get-FileHash -Algorithm SHA256 $exe).Hash;\
                    if(-not $exp -or $exp.ToLower() -ne $act.ToLower()){{ throw 'SHA-256 không khớp' }};\
                    Write-Output ('OK=' + $exe)"
                );
                let result = run_powershell(&script).and_then(|out| {
                    out.lines()
                        .find_map(|l| l.strip_prefix("OK="))
                        .map(|p| p.trim().to_owned())
                        .ok_or_else(|| "không tải được bộ cài".to_owned())
                });
                match result {
                    Ok(exe) => {
                        write_update_log(&format!("đã tải & xác thực {tag}, chạy bộ cài"));
                        let verb = to_wide_null("runas");
                        let file = to_wide_null(&exe);
                        let params = to_wide_null("/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-");
                        // SAFETY: NUL-terminated wide strings live across `ShellExecuteW`.
                        // `runas` shows no prompt when VnKey already runs elevated.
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
                            post_update_event(
                                UPD_FAILED,
                                "Chưa cập nhật: bộ cài cần quyền quản trị (bấm Yes khi Windows hỏi).",
                            );
                        }
                    }
                    Err(e) => {
                        UPDATE_BUSY.store(0, Ordering::Relaxed);
                        write_update_log(&format!("LỖI cập nhật {tag}: {e}"));
                        post_update_event(
                            UPD_FAILED,
                            &format!("Cập nhật thất bại (bản hiện tại vẫn an toàn): {e}"),
                        );
                    }
                }
            });
    }

    fn handle_update_event(hwnd: *mut c_void, kind: usize) {
        let msg = UPDATE_MSG.lock().map(|m| m.clone()).unwrap_or_default();
        match kind {
            UPD_AVAILABLE => {
                show_balloon(
                    hwnd,
                    &format!("VnKey {msg} đã sẵn sàng"),
                    "Bấm vào đây để cập nhật ngay (tự tải, tự xác thực, tự cài).",
                );
                // Windows 11 Focus Assist often hides tray balloons — show an unmistakable
                // non-blocking native Yes/No dialog once per new version on a worker thread.
                let should_prompt = PROMPTED_TAG
                    .lock()
                    .map(|mut p| {
                        if *p == msg {
                            false
                        } else {
                            *p = msg.clone();
                            true
                        }
                    })
                    .unwrap_or(false);
                if should_prompt {
                    let tag = msg.clone();
                    let _ = std::thread::Builder::new()
                        .name("vnkey-update-prompt".to_owned())
                        .spawn(move || {
                            const MB_YESNO: u32 = 0x0000_0004;
                            const MB_ICONINFORMATION: u32 = 0x0000_0040;
                            const MB_SETFOREGROUND: u32 = 0x0001_0000;
                            const MB_TOPMOST: u32 = 0x0004_0000;
                            const IDYES: i32 = 6;
                            let title = to_wide_null(&format!("Cập nhật VnKey {tag}"));
                            let body = to_wide_null(&format!(
                                "Đã có bản mới VnKey {tag} (đang dùng v{}).\r\n\r\n\
                                Bấm Yes để tự động tải, xác thực SHA-256, tự cấp quyền quản trị và cài đặt ngay.",
                                env!("CARGO_PKG_VERSION")
                            ));
                            // SAFETY: NUL-terminated UTF-16 buffers live across `MessageBoxW`.
                            let ans = unsafe {
                                MessageBoxW(
                                    ptr::null_mut(),
                                    body.as_ptr(),
                                    title.as_ptr(),
                                    MB_YESNO | MB_ICONINFORMATION | MB_SETFOREGROUND | MB_TOPMOST,
                                )
                            };
                            if ans == IDYES {
                                start_update_install();
                            }
                        });
                }
            }
            UPD_UP_TO_DATE => show_balloon(
                hwnd,
                "VnKey",
                &format!(
                    "Bạn đang dùng bản mới nhất (v{}).",
                    env!("CARGO_PKG_VERSION")
                ),
            ),
            UPD_INSTALLING => show_balloon(
                hwnd,
                &format!("Đang cập nhật VnKey {msg}…"),
                "Đang tải và xác thực SHA-256. VnKey sẽ tự khởi động lại sau khi cài xong.",
            ),
            _ => show_balloon(hwnd, "VnKey", &msg),
        }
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
        if enabled {
            format!("VnKey: Tiếng Việt [V] ({} đổi)", hk.label())
        } else {
            format!("VnKey: Tiếng Anh [E] ({} đổi)", hk.label())
        }
    }

    /// Declare System-DPI awareness so the Settings window and tray menu render crisp at
    /// 125–200% scaling. Resolved dynamically so `VnKey.exe` still starts on older Windows.
    unsafe fn enable_dpi_awareness() {
        let user32 = to_wide_null("user32.dll");
        let h = LoadLibraryW(user32.as_ptr());
        if !h.is_null() {
            let p = GetProcAddress(h, b"SetProcessDpiAwarenessContext\0".as_ptr());
            if !p.is_null() {
                let f = std::mem::transmute::<*const c_void, unsafe extern "system" fn(isize) -> i32>(
                    p,
                );
                // DPI_AWARENESS_CONTEXT_SYSTEM_AWARE = -2
                if f(-2) != 0 {
                    return;
                }
            }
        }
        let _ = SetProcessDPIAware();
    }

    fn same_host(a: &str, b: &str) -> bool {
        a.trim().to_lowercase() == b.trim().to_lowercase()
    }

    /// Tray action: add / remove the last-used browser tab's host title to `remoteHosts`.
    fn toggle_mark_remote(hwnd: *mut c_void) {
        let title = HOST.with(|cell| {
            cell.try_borrow()
                .ok()
                .and_then(|g| g.as_ref().map(|s| s.last_browser_title.clone()))
                .unwrap_or_default()
        });
        let host = host_from_browser_title(&title);
        if host.chars().count() < 2 {
            return;
        }
        HOST.with(|cell| {
            if let Ok(mut g) = cell.try_borrow_mut() {
                if let Some(st) = g.as_mut() {
                    st.auto_remote_hosts.retain(|h| !same_host(h, &host));
                }
            }
        });
        let Some(path) = win_config_path() else {
            return;
        };
        let mut rt = load_config_with_backup(&path);
        if let Some(pos) = rt.remote_hosts.iter().position(|h| same_host(h, &host)) {
            rt.remote_hosts.remove(pos);
        } else {
            rt.remote_hosts.push(host);
        }
        if save_config_atomic(&path, &rt).is_ok() {
            // SAFETY: `hwnd` is the live tray window owned by this thread.
            unsafe {
                let _ = PostMessageW(hwnd, WM_COMMAND, IDM_RELOAD, 0);
            }
        }
    }

    fn start_keylog(hwnd: *mut c_void) {
        if let Ok(mut v) = DIAG_LINES.lock() {
            v.clear();
        }
        // SAFETY: Plain Win32 tick query + timer on the live tray window.
        unsafe {
            let until = GetTickCount().wrapping_add(KEYLOG_DURATION_MS).max(1);
            DIAG_UNTIL.store(until, Ordering::Relaxed);
            let _ = SetTimer(hwnd, KEYLOG_TIMER_ID, KEYLOG_DURATION_MS, ptr::null());
        }
    }

    fn finish_keylog(hwnd: *mut c_void) {
        // SAFETY: Killing our own timer id on the live tray window.
        unsafe {
            let _ = KillTimer(hwnd, KEYLOG_TIMER_ID);
        }
        DIAG_UNTIL.store(0, Ordering::Relaxed);
        let lines = DIAG_LINES
            .lock()
            .map(|mut v| std::mem::take(&mut *v))
            .unwrap_or_default();
        let header = HOST.with(|cell| {
            cell.try_borrow()
                .ok()
                .and_then(|g| {
                    g.as_ref().map(|s| {
                        format!(
                            "VnKey v{} key log\r\nenabled={} method={:?} hotkey={} remote_policy={:?} remote_hosts={:?} bypass_apps={:?}\r\n\r\n",
                            env!("CARGO_PKG_VERSION"),
                            s.vietnamese_enabled,
                            s.method,
                            s.toggle_hotkey.label(),
                            s.current_cfg.remote_policy,
                            s.remote_hosts,
                            s.bypass_apps
                        )
                    })
                })
                .unwrap_or_default()
        });
        let dir = std::env::var("USERPROFILE")
            .ok()
            .map(|p| std::path::PathBuf::from(p).join("Desktop"))
            .filter(|d| d.is_dir())
            .or_else(|| {
                win_config_path().and_then(|p| p.parent().map(std::path::Path::to_path_buf))
            });
        let Some(dir) = dir else {
            return;
        };
        let out = dir.join("vnkey-keylog.txt");
        let body = format!("{header}{}\r\n", lines.join("\r\n"));
        if std::fs::write(&out, body.as_bytes()).is_ok() {
            if let Some(out_str) = out.to_str() {
                let verb = to_wide_null("open");
                let file = to_wide_null(out_str);
                // SAFETY: NUL-terminated wide strings live across the call.
                unsafe {
                    let _ = ShellExecuteW(
                        hwnd,
                        verb.as_ptr(),
                        file.as_ptr(),
                        ptr::null(),
                        ptr::null(),
                        SW_SHOWNORMAL,
                    );
                }
            }
        }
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
        // SAFETY: `hwnd` is non-null and `buf` is a valid writable UTF-16 buffer.
        let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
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

    fn title_is_remote_session(title: &str) -> bool {
        if title.is_empty() {
            return false;
        }
        let lower = title.to_lowercase();
        [
            "chrome remote desktop",
            "máy tính từ xa",
            "remote desktop",
            "remotedesktop",
            "novnc",
            "guacamole",
            "parsec",
            "rustdesk",
            "anydesk",
            "teamviewer",
            "citrix",
            "splashtop",
            "meshcentral",
            "kasm",
            "pikvm",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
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
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                return full.rsplit(['\\', '/']).next().unwrap_or("").to_owned();
            }
        }
        String::new()
    }

    fn send_backspaces_and_unicode(backspaces: usize, text: &str, fix_browser_autocomplete: bool) {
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
                push_in(INPUT {
                    r#type: INPUT_KEYBOARD,
                    u: INPUT_UNION {
                        ki: KEYBDINPUT {
                            w_vk: VK_RETURN,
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
                            w_vk: VK_RETURN,
                            w_scan: 0,
                            dw_flags: KEYEVENTF_KEYUP,
                            time: 0,
                            dw_extra_info: tag,
                        },
                    },
                });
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
        let slice: &[INPUT] = if use_stack {
            &stack_buf[..stack_len]
        } else {
            &heap_buf
        };
        if !slice.is_empty() {
            // SAFETY: `slice` is a valid contiguous slice of `INPUT` structs.
            unsafe {
                let _ = SendInput(
                    slice.len() as u32,
                    slice.as_ptr(),
                    size_of::<INPUT>() as i32,
                );
            }
        }
    }

    unsafe extern "system" fn ll_keyboard_proc(code: i32, w_param: usize, l_param: isize) -> isize {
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
                                    st.vietnamese_enabled = !st.vietnamese_enabled;
                                    if !st.last_proc_name.is_empty() {
                                        st.per_app_enabled.insert(
                                            st.last_proc_name.clone(),
                                            st.vietnamese_enabled,
                                        );
                                    }
                                    update_tray_tip(st);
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
            diag_push(kb.time, || {
                format!(
                    "t={} vk=0x{:02X} sc=0x{:X} flags=0x{:X}{} extra={} shift={} ctrl={} alt={}",
                    kb.time,
                    kb.vk_code,
                    kb.scan_code,
                    kb.flags,
                    if kb.flags & 0x10 != 0 {
                        " INJECTED"
                    } else {
                        ""
                    },
                    kb.dw_extra_info != 0,
                    shift,
                    ctrl,
                    alt
                )
            });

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
                            // Force immediate tab-title re-check on the very next keystroke after
                            // any mouse click, and record remote-tab presence if clicking inside
                            // a Chrome Remote Desktop window.
                            st.last_title_check_ms = 0;
                            if st.last_fg_is_browser && st.last_fg_remote {
                                st.last_remote_seen_ms = unsafe { GetTickCount() };
                            }
                        }
                    }
                });
                return true;
            }

            // Customizable global toggle hotkey (`ev_runtime::ToggleHotkey`) with per-app memory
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
                            if st.toggle_hotkey.matches_key(ctrl, alt, shift, vk_ascii) {
                                toggle_hit = true;
                                st.vietnamese_enabled = !st.vietnamese_enabled;
                                if !st.last_proc_name.is_empty() {
                                    st.per_app_enabled
                                        .insert(st.last_proc_name.clone(), st.vietnamese_enabled);
                                }
                                update_tray_tip(st);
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
                            st.session.reset_word();
                            // Force immediate tab-title re-check on the very next keystroke after
                            // any mouse click, and record remote-tab presence if clicking inside
                            // a Chrome Remote Desktop window.
                            st.last_title_check_ms = 0;
                            if st.last_fg_is_browser && st.last_fg_remote {
                                st.last_remote_seen_ms = unsafe { GetTickCount() };
                            }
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
                            // Force immediate tab-title re-check on the very next keystroke after
                            // any mouse click, and record remote-tab presence if clicking inside
                            // a Chrome Remote Desktop window.
                            st.last_title_check_ms = 0;
                            if st.last_fg_is_browser && st.last_fg_remote {
                                st.last_remote_seen_ms = unsafe { GetTickCount() };
                            }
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
                            // Force immediate tab-title re-check on the very next keystroke after
                            // any mouse click, and record remote-tab presence if clicking inside
                            // a Chrome Remote Desktop window.
                            st.last_title_check_ms = 0;
                            if st.last_fg_is_browser && st.last_fg_remote {
                                st.last_remote_seen_ms = unsafe { GetTickCount() };
                            }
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
                    let mut fg_pid: u32 = 0;
                    let fg_tid = if fg.is_null() {
                        0
                    } else {
                        unsafe { GetWindowThreadProcessId(fg, &mut fg_pid) }
                    };
                    st.last_fg_hkl = unsafe { GetKeyboardLayout(fg_tid) };
                    st.key_is_down = [false; 256];
                    let proc_name = foreground_process_name(fg);
                    if !proc_name.is_empty() {
                        if let Some(&remembered) = st.per_app_enabled.get(&proc_name) {
                            if st.vietnamese_enabled != remembered {
                                st.vietnamese_enabled = remembered;
                                update_tray_tip(st);
                            }
                        }
                    }
                    st.last_fg_is_browser = is_browser_process(&proc_name);
                    st.last_fg_bypassed = st
                        .bypass_apps
                        .iter()
                        .any(|b| b.eq_ignore_ascii_case(&proc_name));
                    st.last_proc_name = proc_name;
                    st.last_fg_title.clear();
                }

                // Re-check browser window title (throttled to 200ms during continuous typing so we
                // never stall fast keystrokes with per-key cross-process `WM_GETTEXT` IPC).
                // Auto-learns a remote host tab title ONLY when transitioning from a direct
                // "Chrome Remote Desktop" tab on the same browser HWND within 6 seconds, so BOTH
                // Windows (V) and macOS (V) can stay on Vietnamese simultaneously with 0 conflict.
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
                    if hwnd_changed || cur_title != st.last_fg_title {
                        let trimmed_title = cur_title.trim();
                        let direct_remote =
                            st.last_fg_is_browser && title_is_remote_session(trimmed_title);
                        if direct_remote {
                            st.last_remote_seen_ms = kb.time;
                        } else if !hwnd_changed
                            && st.last_fg_is_browser
                            && st.last_remote_seen_ms != 0
                            && kb.time.wrapping_sub(st.last_remote_seen_ms) <= 6_000
                        {
                            let candidate = host_from_browser_title(trimmed_title);
                            if candidate.chars().count() >= 2
                                && !ev_runtime::is_generic_browser_title(&candidate)
                                && !st.auto_remote_hosts.iter().any(|h| same_host(h, &candidate))
                            {
                                if st.auto_remote_hosts.len() >= 16 {
                                    st.auto_remote_hosts.clear();
                                }
                                st.auto_remote_hosts.push(candidate);
                            }
                            st.last_remote_seen_ms = 0;
                        }
                        let is_remote_tab = st.last_fg_is_browser
                            && (direct_remote
                                || title_matches_remote_host(trimmed_title, &st.remote_hosts)
                                || title_matches_remote_host(trimmed_title, &st.auto_remote_hosts));
                        if st.last_fg_is_browser && !is_remote_tab && !trimmed_title.is_empty() {
                            probe_browser_url_async(fg as usize, trimmed_title.to_owned(), kb.time);
                        }
                        if st.last_fg_is_browser && !trimmed_title.is_empty() {
                            st.last_browser_title = trimmed_title.to_owned();
                        }
                        st.last_fg_remote = is_remote_tab;
                        st.last_fg_title = cur_title;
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
                }
                // Ultra-fast early exit (<5us): skip `GetKeyState` + `ToUnicodeEx` completely when
                // Vietnamese is OFF, app is bypassed, or we are yielding to a remote desktop tab!
                if !st.vietnamese_enabled || st.last_fg_bypassed {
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
                    let from_to_uni = unsafe {
                        if shift {
                            key_state[VK_SHIFT as usize] |= 0x80;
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
                            st.last_fg_hkl,
                        );
                        if n == 1 {
                            char::from_u32(u32::from(uni_buf[0]))
                        } else {
                            None
                        }
                    };
                    from_to_uni.or_else(|| {
                        if (0x41..=0x5A).contains(&kb.vk_code) {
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
                };
                diag_push(kb.time, || {
                    format!(
                        "    app={} browser={} remote_tab={} title={:?} enabled={} bypass={} char={:?}",
                        st.last_proc_name,
                        st.last_fg_is_browser,
                        st.last_fg_remote,
                        st.last_fg_title,
                        st.vietnamese_enabled,
                        st.last_fg_bypassed,
                        uni_char
                    )
                });

                // True held-key auto-repeat guard (games WASD / held Backspace):
                // Require BOTH `key_is_down[vk]` AND short repeat interval (`<= 120ms`) so a
                // dropped `WM_KEYUP` packet over Remote Desktop NEVER sticks a letter in repeat mode!
                // Never treat `VK_PACKET` (`0xE7`) remote Unicode injections as held repeats.
                let vk_idx = (kb.vk_code as usize).min(255);
                let dt_ms = kb.time.wrapping_sub(st.last_key_time);
                let is_held_repeat = kb.vk_code != VK_PACKET
                    && st.key_is_down[vk_idx]
                    && kb.vk_code == st.last_vk
                    && dt_ms <= 120;
                if kb.vk_code != VK_PACKET {
                    st.key_is_down[vk_idx] = true;
                }
                st.last_vk = kb.vk_code;
                st.last_key_time = kb.time;
                if is_held_repeat {
                    st.session.reset_word();
                    return false;
                }

                let ev = WinKeyEvent {
                    scan_code: kb.scan_code as u16,
                    virtual_key: kb.vk_code as u16,
                    unicode_char: uni_char,
                    modifiers: KeyModifiers {
                        shift,
                        ctrl,
                        alt,
                        meta: false,
                    },
                    timestamp_ms: u64::from(kb.time),
                    rtt_ms: 2,
                    is_synthetic: false,
                };

                let directive = st.session.handle_key(&ev);
                diag_push(kb.time, || format!("    -> {directive:?}"));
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
                        let fix_ac = st.fix_autocomplete && st.last_fg_is_browser && !st.last_fg_remote;
                        send_backspaces_and_unicode(backspaces, &text, fix_ac);
                        true
                    }
                    WinDirective::SafeCommitUnicode { text, .. }
                    | WinDirective::TsfCommitComposition { text, .. } => {
                        send_backspaces_and_unicode(0, &text, false);
                        true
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

    unsafe extern "system" fn ll_mouse_proc(code: i32, w_param: usize, l_param: isize) -> isize {
        if code >= 0 && (w_param == WM_LBUTTONDOWN || w_param == WM_RBUTTONDOWN) {
            let _ = catch_unwind(AssertUnwindSafe(|| {
                HOST.with(|cell| {
                    if let Ok(mut guard) = cell.try_borrow_mut() {
                        if let Some(st) = guard.as_mut() {
                            st.session.reset_word();
                            // Force immediate tab-title re-check on the very next keystroke after
                            // any mouse click, and record remote-tab presence if clicking inside
                            // a Chrome Remote Desktop window.
                            st.last_title_check_ms = 0;
                            if st.last_fg_is_browser && st.last_fg_remote {
                                st.last_remote_seen_ms = unsafe { GetTickCount() };
                            }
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
        match msg {
            WM_TRAYICON => {
                let ev = l_param as usize;
                if ev == WM_LBUTTONUP {
                    HOST.with(|cell| {
                        if let Ok(mut guard) = cell.try_borrow_mut() {
                            if let Some(st) = guard.as_mut() {
                                st.vietnamese_enabled = !st.vietnamese_enabled;
                                update_tray_tip(st);
                            }
                        }
                    });
                } else if ev == WM_RBUTTONUP {
                    show_context_menu(hwnd);
                } else if ev == NIN_BALLOONUSERCLICK && !pending_update_tag().is_empty() {
                    start_update_install();
                }
                0
            }
            WM_UPDATE_EVENT => {
                handle_update_event(hwnd, w_param);
                0
            }
            WM_COMMAND => {
                let id = w_param & 0xFFFF;
                match id {
                    IDM_TOGGLE => HOST.with(|cell| {
                        if let Ok(mut guard) = cell.try_borrow_mut() {
                            if let Some(st) = guard.as_mut() {
                                st.vietnamese_enabled = !st.vietnamese_enabled;
                                update_tray_tip(st);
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
                                    let mut rt = load_config_with_backup(&path);
                                    rt.engine.method = st.method;
                                    let _ = save_config_atomic(&path, &rt);
                                }
                            }
                        }
                    }),
                    IDM_SETTINGS => {
                        // Open native Win32 Settings window directly inside `VnKey.exe` (< 5ms,
                        // 0 PowerShell/WPF crashes over Remote Desktop, instant hot-reload).
                        crate::win32_settings::open_native_settings(hwnd);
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
                    IDM_RELOAD => HOST.with(|cell| {
                        if let Ok(mut guard) = cell.try_borrow_mut() {
                            if let Some(st) = guard.as_mut() {
                                let loaded = load_windows_config();
                                st.method = loaded.cfg.method;
                                st.vietnamese_enabled = loaded.enabled;
                                st.toggle_hotkey = loaded.toggle_hotkey;
                                st.fix_autocomplete = loaded.fix_autocomplete;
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
                    IDM_MARK_REMOTE => toggle_mark_remote(hwnd),
                    IDM_UPDATE_NOW => start_update_install(),
                    IDM_CHECK_UPDATE => spawn_manual_check(),
                    IDM_KEYLOG => {
                        if DIAG_UNTIL.load(Ordering::Relaxed) == 0 {
                            start_keylog(hwnd);
                        } else {
                            finish_keylog(hwnd);
                        }
                    }
                    IDM_DIAG => HOST.with(|cell| {
                        if let Ok(guard) = cell.try_borrow() {
                            if let Some(st) = guard.as_ref() {
                                if let Ok(profile) = std::env::var("USERPROFILE") {
                                    let out_path = std::path::PathBuf::from(profile)
                                        .join("Desktop")
                                        .join("ev-diagnostics.json");
                                    let _ = std::fs::write(
                                        out_path,
                                        st.session.export_diagnostics_json(),
                                    );
                                }
                            }
                        }
                    }),
                    IDM_EXIT => {
                        let _ = DestroyWindow(hwnd);
                    }
                    _ => {}
                }
                0
            }
            WM_TIMER => {
                if w_param == KEYLOG_TIMER_ID {
                    finish_keylog(hwnd);
                }
                0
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
        let (enabled, method, hk, browser_title, remote_hosts) = HOST.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|s| {
                    (
                        s.vietnamese_enabled,
                        s.method,
                        s.toggle_hotkey,
                        s.last_browser_title.clone(),
                        s.remote_hosts.clone(),
                    )
                })
                .unwrap_or((
                    true,
                    InputMethod::Telex,
                    ToggleHotkey::AltZ,
                    String::new(),
                    Vec::new(),
                ))
        });

        let lbl_toggle = to_wide_null(&if enabled {
            format!("Tiếng Việt [V]  ({})", hk.label())
        } else {
            format!("Tiếng Anh [E]  ({})", hk.label())
        });
        let upd_tag = pending_update_tag();
        if !upd_tag.is_empty() {
            let busy = UPDATE_BUSY.load(Ordering::Relaxed) != 0;
            let lbl_upd = to_wide_null(&if busy {
                format!("Đang cập nhật lên {upd_tag}…")
            } else {
                format!("⬆ Cập nhật lên {upd_tag} (bấm để cài ngay)")
            });
            let _ = AppendMenuW(menu, MF_STRING, IDM_UPDATE_NOW, lbl_upd.as_ptr());
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        }
        let _ = AppendMenuW(
            menu,
            MF_STRING | if enabled { MF_CHECKED } else { 0 },
            IDM_TOGGLE,
            lbl_toggle.as_ptr(),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        // Compact "Kiểu gõ" submenu
        let method_menu = CreatePopupMenu();
        if !method_menu.is_null() {
            for (id, name, m) in [
                (IDM_TELEX, "Telex", InputMethod::Telex),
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
            let lbl_method = to_wide_null("Kiểu gõ");
            let _ = AppendMenuW(menu, MF_POPUP, method_menu as usize, lbl_method.as_ptr());
        }

        // Full Clipboard text toolkit (encoding conversion, diacritic strip, case transforms)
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
                (IDM_CLIP_STRIP, "Loại bỏ dấu tiếng Việt"),
                (IDM_CLIP_UPPER, "CHUYỂN SANG CHỮ HOA"),
                (IDM_CLIP_LOWER, "chuyển sang chữ thường"),
                (IDM_CLIP_TITLE, "Viết Hoa Chữ Cái Đầu"),
                (IDM_CLIP_INVERT, "Đảo chữ HOA ↔ thường"),
            ] {
                let w = to_wide_null(name);
                let _ = AppendMenuW(clip_menu, MF_STRING, id, w.as_ptr());
            }
            let lbl_clip = to_wide_null("Công cụ Clipboard");
            let _ = AppendMenuW(menu, MF_POPUP, clip_menu as usize, lbl_clip.as_ptr());
        }

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        let host = host_from_browser_title(&browser_title);
        if host.chars().count() >= 2 {
            let short: String = host.chars().take(40).collect();
            let marked = remote_hosts.iter().any(|h| same_host(h, &host));
            let lbl = to_wide_null(&if marked {
                format!("Máy từ xa: {short} (bấm để bỏ)")
            } else {
                format!("Đánh dấu tab \"{short}\" là máy từ xa")
            });
            let _ = AppendMenuW(
                menu,
                MF_STRING | if marked { MF_CHECKED } else { 0 },
                IDM_MARK_REMOTE,
                lbl.as_ptr(),
            );
        }
        let keylog_on = DIAG_UNTIL.load(Ordering::Relaxed) != 0;
        let lbl_kl = to_wide_null(if keylog_on {
            "Dừng và mở log chẩn đoán phím"
        } else {
            "Ghi log chẩn đoán phím (2 phút)"
        });
        let _ = AppendMenuW(
            menu,
            MF_STRING | if keylog_on { MF_CHECKED } else { 0 },
            IDM_KEYLOG,
            lbl_kl.as_ptr(),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        let lbl_chk = to_wide_null(&format!(
            "Kiểm tra cập nhật (đang dùng v{})",
            env!("CARGO_PKG_VERSION")
        ));
        let _ = AppendMenuW(menu, MF_STRING, IDM_CHECK_UPDATE, lbl_chk.as_ptr());
        let lbl_cfg = to_wide_null("Cài đặt VnKey…");
        let _ = AppendMenuW(menu, MF_STRING, IDM_SETTINGS, lbl_cfg.as_ptr());
        let lbl_exit = to_wide_null("Thoát VnKey");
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
            if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                let class_name = to_wide_null("EVTrayWindowClass");
                let existing = FindWindowW(class_name.as_ptr(), ptr::null());
                if !existing.is_null() {
                    let _ = PostMessageW(existing, WM_COMMAND, IDM_SETTINGS, 0);
                }
                let _ = CloseHandle(mutex);
                return;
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

            let title = to_wide_null("EV");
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

            let mut fallback_icon: *mut c_void = ptr::null_mut();
            let sm_cx = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    let ico = dir.join("EV.ico");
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
                h_icon: if loaded.enabled { hicon_v } else { hicon_e },
                sz_tip: [0; 128],
            };
            fill_tip(
                &mut nid.sz_tip,
                &tray_tip_text(loaded.enabled, loaded.toggle_hotkey),
            );
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let init_method = loaded.cfg.method;
            let mut init_session = WinSession::new(loaded.cfg.clone());
            apply_macros(&mut init_session, &loaded.macros);
            HOST.with(|cell| {
                *cell.borrow_mut() = Some(HostState {
                    session: init_session,
                    current_cfg: loaded.cfg,
                    vietnamese_enabled: loaded.enabled,
                    method: init_method,
                    toggle_hotkey: loaded.toggle_hotkey,
                    fix_autocomplete: loaded.fix_autocomplete,
                    hwnd,
                    hicon_v,
                    hicon_e,
                    last_fg_hwnd: 0,
                    last_fg_hkl: ptr::null_mut(),
                    last_proc_name: String::new(),
                    last_fg_is_browser: false,
                    last_fg_title: String::new(),
                    last_title_check_ms: 0,
                    last_remote_seen_ms: 0,
                    auto_remote_hosts: Vec::new(),
                    last_fg_remote: false,
                    last_browser_title: String::new(),
                    remote_hosts: loaded.remote_hosts,
                    last_fg_bypassed: false,
                    bypass_apps: loaded.bypass_apps,
                    last_vk: 0,
                    last_key_time: 0,
                    key_is_down: [false; 256],
                    pending_ctrl_shift: false,
                    per_app_enabled: BTreeMap::new(),
                });
            });
            // Background update check (20s after launch, then every 6h) -> tray balloon, 1-click install
            TRAY_HWND_G.store(hwnd as usize, Ordering::Relaxed);
            spawn_update_checker();

            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, ll_keyboard_proc, ptr::null_mut(), 0);
            let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, ll_mouse_proc, ptr::null_mut(), 0);

            let mut msg = MSG {
                hwnd: ptr::null_mut(),
                message: 0,
                w_param: 0,
                l_param: 0,
                time: 0,
                pt: POINT { x: 0, y: 0 },
            };
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                // Route Tab / Shift+Tab / Enter / Esc to the native Settings window.
                let settings = crate::win32_settings::current_settings_hwnd() as *mut c_void;
                if !settings.is_null() && IsDialogMessageW(settings, &mut msg) != 0 {
                    continue;
                }
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }

            if !hook.is_null() {
                let _ = UnhookWindowsHookEx(hook);
            }
            if !mouse_hook.is_null() {
                let _ = UnhookWindowsHookEx(mouse_hook);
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
