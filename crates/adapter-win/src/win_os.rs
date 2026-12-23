// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Windows OS probe abstraction (UIPI/Elevation, Password edit style `ES_PASSWORD`,
//! and `GetClipboardSequenceNumber()`).
//!
//! On `#[cfg(target_os = "windows")]`, `WinHostProbe` links directly against `user32.dll`
//! (Win32 SDK 10.0.19041+, zero external crates) for `GetClipboardSequenceNumber()` and
//! `GetWindowLongW(hwnd, GWL_STYLE)` (`ES_PASSWORD = 0x0020`).
//! On non-Windows hosts (e.g. macOS/Linux dev), `WinHostProbe` provides a safe compile-time stub.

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
#[link(name = "user32")]
extern "system" {
    fn GetClipboardSequenceNumber() -> u32;
    fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
}

/// Real Windows `user32.dll` probe on Windows targets; safe fallback on non-Windows targets.
#[derive(Debug, Default, Clone, Copy)]
pub struct WinHostStubProbe;

impl WinOsProbe for WinHostStubProbe {
    fn elevation_state(&self, _foreground_hwnd: u64) -> WinElevationState {
        WinElevationState::SameIntegrity
    }

    #[allow(unsafe_code)]
    fn clipboard_sequence_number(&self) -> u32 {
        #[cfg(target_os = "windows")]
        {
            // SAFETY: `GetClipboardSequenceNumber` is a thread-safe, side-effect-free Win32 API
            // taking no arguments and returning a monotonic `DWORD` (`u32`).
            unsafe { GetClipboardSequenceNumber() }
        }
        #[cfg(not(target_os = "windows"))]
        {
            0
        }
    }

    #[allow(unsafe_code)]
    fn is_password_control(&self, foreground_hwnd: u64, class_name: &str) -> bool {
        if class_name.eq_ignore_ascii_case("Credential Dialog Xaml Host") {
            return true;
        }
        #[cfg(target_os = "windows")]
        {
            if foreground_hwnd != 0 {
                const GWL_STYLE: i32 = -16;
                const ES_PASSWORD: i32 = 0x0020;
                // SAFETY: `GetWindowLongW` safely returns 0 if `hwnd` is invalid or closed.
                let style = unsafe { GetWindowLongW(foreground_hwnd as isize, GWL_STYLE) };
                return (style & ES_PASSWORD) != 0;
            }
        }
        let _ = foreground_hwnd;
        false
    }
}
