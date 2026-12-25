// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Windows OS probe abstraction (focused child `Edit` control `ES_PASSWORD` via `GetGUIThreadInfo`,
//! and `GetClipboardSequenceNumber`).

/// Elevation / UIPI relationship between `EnVi` process and foreground window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinElevationState {
    /// Same integrity level (allow normal SendInput / TSF handling).
    SameIntegrity,
    /// Foreground window is elevated (Admin/UAC) while hook process is medium integrity.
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

    #[repr(C)]
    struct GUITHREADINFO {
        cb_size: u32,
        flags: u32,
        hwnd_active: *mut c_void,
        hwnd_focus: *mut c_void,
        hwnd_capture: *mut c_void,
        hwnd_menu_owner: *mut c_void,
        hwnd_move_size: *mut c_void,
        hwnd_caret: *mut c_void,
        rc_caret: [i32; 4],
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn GetClipboardSequenceNumber() -> u32;
        fn GetWindowLongW(hwnd: *mut c_void, index: i32) -> i32;
        fn GetClassNameW(hwnd: *mut c_void, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
        fn GetGUIThreadInfo(id_thread: u32, lpgui: *mut GUITHREADINFO) -> i32;
    }

    pub fn probe_focused_password_style(foreground_hwnd: u64) -> bool {
        if foreground_hwnd == 0 {
            return false;
        }
        const GWL_STYLE: i32 = -16;
        const ES_PASSWORD: i32 = 0x0020;
        // SAFETY: Query the foreground thread's focused child control (`hwndFocus`) and ONLY
        // check `ES_PASSWORD` when the control class is actually `Edit` / `RichEdit`.
        unsafe {
            let mut pid: u32 = 0;
            let tid = GetWindowThreadProcessId(foreground_hwnd as usize as *mut c_void, &mut pid);
            let mut gti = GUITHREADINFO {
                cb_size: size_of::<GUITHREADINFO>() as u32,
                flags: 0,
                hwnd_active: std::ptr::null_mut(),
                hwnd_focus: std::ptr::null_mut(),
                hwnd_capture: std::ptr::null_mut(),
                hwnd_menu_owner: std::ptr::null_mut(),
                hwnd_move_size: std::ptr::null_mut(),
                hwnd_caret: std::ptr::null_mut(),
                rc_caret: [0; 4],
            };
            let target =
                if tid != 0 && GetGUIThreadInfo(tid, &mut gti) != 0 && !gti.hwnd_focus.is_null() {
                    gti.hwnd_focus
                } else {
                    return false;
                };
            let mut cls_buf = [0u16; 64];
            let cls_len = GetClassNameW(target, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
            if cls_len <= 0 {
                return false;
            }
            let cls = String::from_utf16_lossy(&cls_buf[..cls_len as usize]);
            if !super::is_edit_class(&cls) {
                return false;
            }
            let style = GetWindowLongW(target, GWL_STYLE);
            (style & ES_PASSWORD) != 0
        }
    }
}

/// Ô chữ có nhiều tên lớp: `Edit`, `RichEdit50W`, `WindowsForms10.EDIT.app…` (.NET), `TEdit` (Delphi).
#[cfg(any(target_os = "windows", test))]
fn is_edit_class(class_name: &str) -> bool {
    class_name.to_ascii_lowercase().contains("edit")
}

/// Real Windows `user32.dll` probe on Windows targets; safe fallback on non-Windows targets.
#[derive(Debug, Default, Clone, Copy)]
pub struct WinHostStubProbe;

impl WinOsProbe for WinHostStubProbe {
    fn elevation_state(&self, _foreground_hwnd: u64) -> WinElevationState {
        // Never self-block Vietnamese typing via `OpenProcess` guesswork (which fails on Chrome
        // sandbox, Edge, protected Windows 11 apps, and remote-desktop hosts even when `SendInput`
        // works cleanly). Let `SendInput` execute directly.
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
            win_probe_ffi::probe_focused_password_style(foreground_hwnd)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = foreground_hwnd;
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_edit_class;

    #[test]
    fn dotnet_and_delphi_text_boxes_are_edit_controls() {
        for class in [
            "Edit",
            "RichEdit50W",
            "WindowsForms10.EDIT.app.0.141b42a_r6_ad1",
            "TEdit",
        ] {
            assert!(is_edit_class(class), "{class}");
        }
        assert!(!is_edit_class("Chrome_RenderWidgetHostHWND"));
    }
}
