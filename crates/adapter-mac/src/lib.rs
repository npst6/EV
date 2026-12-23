// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `adapter-mac`: macOS Input Method Kit (IMK) adapter + Secure Event Input guard + panic-safe C-ABI bridge.
//!
//! Architecture boundary:
//! - `imk_controller` (`#[forbid(unsafe_code)]`): pure Rust IMK session controller translating
//!   macOS `NSEvent` keycodes/modifiers & client bundle IDs into `ime-protocol` events and `MacImkDirective`s.
//! - `secure_input`: isolated Carbon framework FFI calling `IsSecureEventInputEnabled()` on macOS.
//! - `ffi`: panic-safe `extern "C"` bridge (`catch_unwind` + null-pointer guards) for Swift/ObjC `IMKInputController`.

pub mod ffi;
pub mod imk_controller;
pub mod secure_input;

pub use imk_controller::{
    is_remote_desktop_bundle, translate_mac_key, MacImkDirective, MacImkSession, MacKeyEvent,
};
pub use secure_input::{is_secure_event_input_enabled, MacCarbonSecureInput, SecureInputDetector};
