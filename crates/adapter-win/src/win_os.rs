// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Windows OS probe abstraction (UIPI/Elevation via process integrity level,
//! focused child control `ES_PASSWORD` via `GetGUIThreadInfo`, and `GetClipboardSequenceNumber`).
//!
//! On `#[cfg(target_os = "windows")]`, `WinHostStubProbe` links directly against `user32.dll`,
//! `kernel32.dll`, and `advapi32.dll` (zero external crates).
//! On non-Windows hosts (e.g. macOS/Linux dev), it provides a safe compile-time stub.

/// Elevation / UIPI relationship between `EV` process and foreground window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinElevationState {
    /// Same integrity level (normal user -> normal user, or TSF in-process COM DLL).
    SameIntegrity,
    /// Foreground window is elevated (Admin/UAC) while hook process is medium integrity (UIPI blocks SendInput).
    BlockedByUipi,
}

/// Abstract OS probe so all Windows policy logic is 100% unit-testable on any host.
pub trait WinOsProbe: std::fmt::Debug {
    fn elevation_state(&self, foreground_hwnd: u64) -> WinElevationState;
    fn clipboard_sequence_number(&self) -> u32;
    fn is_password_control(&self, foreground_hwnd: u64, class_name: &str) -> bool;
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code, clippy::upper_case_acronyms)]
mod win_probe_ffi {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr;

    #[repr(C)]
    struct GUITHREADINFO {
        cb_size: u32,
        flags: u32,
        hwnd_active: isize,
        hwnd_focus: isize,
        hwnd_capture: isize,
        hwnd_menu_owner: isize,
        hwnd_move_size: isize,
        hwnd_caret: isize,
        rc_caret: [i32; 4],
    }

    #[repr(C)]
    struct SID_AND_ATTRIBUTES {
        sid: *mut c_void,
        attributes: u32,
    }

    #[repr(C)]
    struct TOKEN_MANDATORY_LABEL {
        label: SID_AND_ATTRIBUTES,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn GetClipboardSequenceNumber() -> u32;
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
        fn GetClassNameW(hwnd: isize, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, lpdw_process_id: *mut u32) -> u32;
        fn GetGUIThreadInfo(id_thread: u32, lpgui: *mut GUITHREADINFO) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn GetCurrentProcessId() -> u32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(
            process_handle: *mut c_void,
            desired_access: u32,
            token_handle: *mut *mut c_void,
        ) -> i32;
        fn GetTokenInformation(
            token_handle: *mut c_void,
            token_info_class: u32,
            token_info: *mut c_void,
            token_info_len: u32,
            return_len: *mut u32,
        ) -> i32;
        fn GetSidSubAuthorityCount(p_sid: *mut c_void) -> *mut u8;
        fn GetSidSubAuthority(p_sid: *mut c_void, n_sub_authority: u32) -> *mut u32;
    }

    fn process_integrity_rid(process_handle: *mut c_void) -> Option<u32> {
        const TOKEN_QUERY: u32 = 0x0008;
        const TOKEN_INTEGRITY_LEVEL: u32 = 25;
        let mut token: *mut c_void = ptr::null_mut();
        // SAFETY: Valid process handle and out-pointer.
        if unsafe { OpenProcessToken(process_handle, TOKEN_QUERY, &mut token) } == 0
            || token.is_null()
        {
            return None;
        }
        let mut buf = [0u8; 256];
        let mut ret_len: u32 = 0;
        // SAFETY: `buf` is a 256-byte writable buffer sized for `TOKEN_MANDATORY_LABEL` + SID.
        let ok = unsafe {
            GetTokenInformation(
                token,
                TOKEN_INTEGRITY_LEVEL,
                buf.as_mut_ptr().cast::<c_void>(),
                buf.len() as u32,
                &mut ret_len,
            )
        };
        // SAFETY: `token` is non-null from `OpenProcessToken`.
        unsafe {
            let _ = CloseHandle(token);
        }
        if ok == 0 || (ret_len as usize) < size_of::<TOKEN_MANDATORY_LABEL>() {
            return None;
        }
        // SAFETY: Buffer was filled by `GetTokenInformation(TokenIntegrityLevel)`.
        unsafe {
            let label = &*(buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>());
            if label.label.sid.is_null() {
                return None;
            }
            let count_ptr = GetSidSubAuthorityCount(label.label.sid);
            if count_ptr.is_null() || *count_ptr == 0 {
                return None;
            }
            let rid_ptr = GetSidSubAuthority(label.label.sid, u32::from(*count_ptr - 1));
            if rid_ptr.is_null() {
                None
            } else {
                Some(*rid_ptr)
            }
        }
    }

    pub fn probe_elevation_blocked(foreground_hwnd: u64) -> bool {
        if foreground_hwnd == 0 {
            return false;
        }
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let mut pid: u32 = 0;
        // SAFETY: `GetWindowThreadProcessId` validates `hwnd` safely.
        unsafe {
            let _ = GetWindowThreadProcessId(foreground_hwnd as isize, &mut pid);
            if pid == 0 || pid == GetCurrentProcessId() {
                return false;
            }
            let self_rid = process_integrity_rid(GetCurrentProcess()).unwrap_or(0x2000);
            let proc_h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if proc_h.is_null() {
                // Access denied opening target process from medium integrity indicates elevated/protected target.
                return self_rid < 0x3000;
            }
            let target_rid = process_integrity_rid(proc_h);
            let _ = CloseHandle(proc_h);
            match target_rid {
                Some(t_rid) => t_rid > self_rid,
                None => self_rid < 0x3000,
            }
        }
    }

    pub fn probe_focused_password_style(foreground_hwnd: u64) -> bool {
        if foreground_hwnd == 0 {
            return false;
        }
        const GWL_STYLE: i32 = -16;
        const ES_PASSWORD: i32 = 0x0020;
        // SAFETY: Query the foreground thread's focused child control (`hwndFocus`) so
        // `ES_PASSWORD` is checked on the actual Edit control rather than the top-level window.
        unsafe {
            let mut pid: u32 = 0;
            let tid = GetWindowThreadProcessId(foreground_hwnd as isize, &mut pid);
            let mut gti = GUITHREADINFO {
                cb_size: size_of::<GUITHREADINFO>() as u32,
                flags: 0,
                hwnd_active: 0,
                hwnd_focus: 0,
                hwnd_capture: 0,
                hwnd_menu_owner: 0,
                hwnd_move_size: 0,
                hwnd_caret: 0,
                rc_caret: [0; 4],
            };
            let target = if tid != 0 && GetGUIThreadInfo(tid, &mut gti) != 0 && gti.hwnd_focus != 0
            {
                gti.hwnd_focus
            } else {
                return false;
            };
            // `ES_PASSWORD (0x0020)` is ONLY defined for Win32 `Edit` / `RichEdit` controls!
            // On Chrome/Electron/WPF/custom windows, bit `0x0020` has unrelated class meanings
            // and checking it blindly would permanently force PassThrough on the whole app.
            let mut cls_buf = [0u16; 64];
            let cls_len = GetClassNameW(target, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
            if cls_len <= 0 {
                return false;
            }
            let cls = String::from_utf16_lossy(&cls_buf[..cls_len as usize]);
            let is_edit =
                cls.eq_ignore_ascii_case("Edit") || cls.to_ascii_lowercase().contains("richedit");
            if !is_edit {
                return false;
            }
            let style = GetWindowLongW(target, GWL_STYLE);
            (style & ES_PASSWORD) != 0
        }
    }
}

/// Real Windows `user32.dll`/`advapi32.dll` probe on Windows targets; safe fallback on non-Windows targets.
#[derive(Debug, Default, Clone, Copy)]
pub struct WinHostStubProbe;

impl WinOsProbe for WinHostStubProbe {
    fn elevation_state(&self, foreground_hwnd: u64) -> WinElevationState {
        #[cfg(target_os = "windows")]
        {
            if win_probe_ffi::probe_elevation_blocked(foreground_hwnd) {
                return WinElevationState::BlockedByUipi;
            }
        }
        let _ = foreground_hwnd;
        WinElevationState::SameIntegrity
    }

    #[allow(unsafe_code)]
    fn clipboard_sequence_number(&self) -> u32 {
        #[cfg(target_os = "windows")]
        {
            // SAFETY: `GetClipboardSequenceNumber` is a thread-safe, side-effect-free Win32 API.
            unsafe { win_probe_ffi::GetClipboardSequenceNumber() }
        }
        #[cfg(not(target_os = "windows"))]
        {
            0
        }
    }

    fn is_password_control(&self, foreground_hwnd: u64, class_name: &str) -> bool {
        if class_name.eq_ignore_ascii_case("Credential Dialog Xaml Host") {
            return true;
        }
        #[cfg(target_os = "windows")]
        {
            return win_probe_ffi::probe_focused_password_style(foreground_hwnd);
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = foreground_hwnd;
            false
        }
    }
}
