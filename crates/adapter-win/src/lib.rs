// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `adapter-win`: Tầng kết nối Windows (ưu tiên TSF + `LegacyInject` có kiểm soát + bảo vệ UIPI và chuỗi Clipboard).
//!
//! - `win_controller` (`#[forbid(unsafe_code)]`): điều phối chế độ TSF/LegacyInject, kiểm tra quyền UIPI,
//!   chốt kép `focus_epoch` + `max_backspaces_cap`, tự nhận diện ứng dụng điều khiển từ xa (`mstsc`, `RustDesk`, ...)
//!   và dự phòng Clipboard có kiểm tra `GetClipboardSequenceNumber`.
//! - `win_os`: giao diện dò hệ thống (`WinOsProbe`) kiểm tra ô mật khẩu và số thứ tự Clipboard.
//! - `ffi`: cầu nối C-ABI chống panic (`catch_unwind` + kiểm NULL) cho TSF COM DLL.

pub mod ffi;
#[cfg_attr(not(target_os = "windows"), allow(dead_code, unused_imports))]
mod settings;
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod win32_focus;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod win32_secret;
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod win32_sound;
#[cfg(target_os = "windows")]
pub mod win32_spawn;
#[cfg(target_os = "windows")]
mod win32_startup;
pub mod win32_tray;
pub mod win_controller;
pub mod win_os;

pub use win_controller::{
    is_remote_win_process, ClipboardFallbackPlan, WinDirective, WinFocusInfo, WinKeyEvent,
    WinSession,
};
pub use win_os::{WinElevationState, WinHostStubProbe, WinOsProbe};
