// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Hằng số, kiểu dữ liệu, khai báo Win32 FFI và trạng thái HostState.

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
    fn WinHttpQueryHeaders(
        h_request: *mut c_void,
        dw_info_level: u32,
        pwsz_name: *const u16,
        lp_buffer: *mut c_void,
        lpdw_buffer_length: *mut u32,
        lpdw_index: *mut u32,
    ) -> i32;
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

