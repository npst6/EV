#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Windows OS probe abstraction (UIPI/Elevation, Password edit style `ES_PASSWORD`,
//! and `GetClipboardSequenceNumber()`).
//!
//! Target SDK assumption for native Windows build: Win32 SDK `10.0.22621` (`windows` crate `0.58+`).
//! On non-Windows hosts (e.g. macOS CI/dev), `WinHostStubProbe` provides a safe compile-time stub
//! (`UNVERIFIED_ON_HOST` for real Win32 syscalls).

/// Elevation / UIPI relationship between `vietime-rs` process and foreground window.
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

/// Safe non-Windows fallback probe (`UNVERIFIED_ON_HOST` for real Win32 APIs).
#[derive(Debug, Default, Clone, Copy)]
pub struct WinHostStubProbe;

impl WinOsProbe for WinHostStubProbe {
    fn elevation_state(&self, _foreground_hwnd: u64) -> WinElevationState {
        WinElevationState::SameIntegrity
    }

    fn clipboard_sequence_number(&self) -> u32 {
        0
    }

    fn is_password_control(&self, _foreground_hwnd: u64, class_name: &str) -> bool {
        class_name.eq_ignore_ascii_case("Credential Dialog Xaml Host")
    }
}
