// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! macOS Secure Event Input detection via Apple Carbon HIToolbox (`IsSecureEventInputEnabled`).
//!
//! Target SDK assumption: macOS 10.15+ (Apple Silicon / Intel) `Carbon.framework` (HIToolbox).
//! Linking and execution are verified on the local macOS host via `cargo test`; live password-field
//! GUI prompt interception inside an installed `.app` InputMethod bundle remains `UNVERIFIED_ON_HOST`.

/// Abstraction for Secure Event Input detection so `MacImkSession` is 100% unit-testable.
pub trait SecureInputDetector: std::fmt::Debug {
    fn is_secure_input_enabled(&self) -> bool;
}

/// Real macOS detector calling `Carbon.framework::IsSecureEventInputEnabled()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct MacCarbonSecureInput;

impl SecureInputDetector for MacCarbonSecureInput {
    fn is_secure_input_enabled(&self) -> bool {
        is_secure_event_input_enabled()
    }
}

#[cfg(target_os = "macos")]
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    /// Apple HIToolbox API: `Boolean IsSecureEventInputEnabled(void);`
    /// `Boolean` in macOS Carbon (`MacTypes.h`) is `unsigned char` (`u8`), where `0 == false`.
    fn IsSecureEventInputEnabled() -> u8;
}

/// Returns `true` when macOS Secure Event Input is active (password fields, Terminal Secure Keyboard Entry,
/// sudo prompts, Keychain/1Password dialogs). On non-macOS targets, returns `false`.
#[must_use]
#[allow(unsafe_code)]
pub fn is_secure_event_input_enabled() -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: `IsSecureEventInputEnabled` is a thread-safe, side-effect-free Carbon HIToolbox
        // C function taking no arguments and returning a `Boolean` (`u8`: 0 = false, non-zero = true).
        unsafe { IsSecureEventInputEnabled() != 0 }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}
