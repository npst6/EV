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

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod mac_cache {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::OnceLock;
    use std::time::Instant;

    static START: OnceLock<Instant> = OnceLock::new();
    /// Single-word atomic packing `(timestamp_ms << 1) | active_bit` with Acquire/Release
    /// ordering so Apple Silicon (ARM64) can never observe a torn/reordered `(ts, val)` pair.
    /// Value `0` means invalidated / uninitialized.
    static PACKED_STATE: AtomicU64 = AtomicU64::new(0);

    pub fn invalidate() {
        PACKED_STATE.store(0, Ordering::Release);
    }

    pub fn is_enabled() -> bool {
        let now_ms = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
        let packed = PACKED_STATE.load(Ordering::Acquire);
        if packed != 0 {
            let prev_ms = packed >> 1;
            if now_ms.saturating_sub(prev_ms) < 100 {
                return (packed & 1) != 0;
            }
        }
        // SAFETY: `IsSecureEventInputEnabled` is a thread-safe, side-effect-free Carbon HIToolbox
        // C function taking no arguments and returning a `Boolean` (`u8`: 0 = false, non-zero = true).
        let active = unsafe { super::IsSecureEventInputEnabled() != 0 };
        let ts = now_ms.max(1) & ((1u64 << 63) - 1);
        PACKED_STATE.store((ts << 1) | u64::from(active), Ordering::Release);
        active
    }
}

/// Immediately invalidate the cached Secure Event Input state (call on focus change, `Tab`,
/// `Enter`, or mouse click so password fields never experience a 100ms stale-cache window).
pub fn invalidate_secure_input_cache() {
    #[cfg(target_os = "macos")]
    mac_cache::invalidate();
}

/// Returns `true` when macOS Secure Event Input is active (password fields, Terminal Secure Keyboard Entry,
/// sudo prompts, Keychain/1Password dialogs). Uses a single-word Acquire/Release atomic cache.
#[must_use]
#[allow(unsafe_code)]
pub fn is_secure_event_input_enabled() -> bool {
    #[cfg(target_os = "macos")]
    {
        mac_cache::is_enabled()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}
