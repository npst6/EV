// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! `adapter-win`: Windows TSF-first + controlled `LegacyInject` + UIPI/Elevation + Clipboard-sequence guard.
//!
//! - `win_controller` (`#[forbid(unsafe_code)]`): TSF/IMM32/LegacyInject mode negotiation, UIPI
//!   elevation degradation detection, `focus_epoch` + `max_backspaces_cap` double-check before injection,
//!   remote-desktop (`mstsc`, `RustDesk`, `AnyDesk`, `TeamViewer`) `SafeCommit` auto-switch,
//!   and `GetClipboardSequenceNumber`-guarded clipboard fallback.
//! - `win_os`: OS probe trait (`WinOsProbe`) + Win32 SDK contract (`UNVERIFIED_ON_HOST` when built on macOS).
//! - `ffi`: panic-safe C-ABI (`catch_unwind` + null-pointer guards) for C++/WinRT TSF COM DLL host.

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
mod win32_startup;
pub mod win32_tray;
pub mod win_controller;
pub mod win_os;

pub use win_controller::{
    is_remote_win_process, ClipboardFallbackPlan, WinDirective, WinFocusInfo, WinKeyEvent,
    WinSession,
};
pub use win_os::{WinElevationState, WinHostStubProbe, WinOsProbe};
