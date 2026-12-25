// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `adapter-mac`: Tầng kết nối macOS (IMK / CGEventTap) + cảm biến Secure Event Input + cầu nối C-ABI chống panic.
//!
//! Phân tách ranh giới kiến trúc:
//! - `imk_controller` (`#[forbid(unsafe_code)]`): bộ điều khiển phiên Rust thuần chuyển đổi
//!   mã phím/phím bổ trợ `NSEvent` & mã ứng dụng sang sự kiện `ime-protocol` và chỉ thị `MacImkDirective`.
//! - `secure_input`: FFI cô lập gọi `Carbon.framework::IsSecureEventInputEnabled()` trên macOS.
//! - `ffi`: cầu nối `extern "C"` an toàn (`catch_unwind` + kiểm con trỏ NULL) cho Swift/ObjC.

pub mod ffi;
pub mod imk_controller;
pub mod secure_input;

pub use imk_controller::{
    is_remote_desktop_bundle, translate_mac_key, MacImkDirective, MacImkSession, MacKeyEvent,
};
pub use secure_input::{is_secure_event_input_enabled, MacCarbonSecureInput, SecureInputDetector};
