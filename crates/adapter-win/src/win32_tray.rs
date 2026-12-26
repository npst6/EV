// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Windows System Tray (`Shell_NotifyIconW`) + live `WH_KEYBOARD_LL` + `SendInput` Unicode host.
//!
//! All Win32 FFI calls are strictly isolated to `#[cfg(target_os = "windows")]` with `catch_unwind`
//! guards and clean teardown (`UnhookWindowsHookEx` + `Shell_NotifyIconW(NIM_DELETE)`).

#[cfg(not(target_os = "windows"))]
pub fn run_windows_tray_ime() {
    println!("EnVi tray host is only available on Windows.");
}

#[cfg(target_os = "windows")]
pub fn run_windows_tray_ime() {
    win32_impl::run();
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code, clippy::upper_case_acronyms)]
mod win32_impl {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

    use std::sync::Mutex;

    use envi_runtime::{generate_synthetic_nonce, title_matches_remote_host, ToggleHotkey};
    use ime_protocol::{InputMethod, KeyModifiers, LayoutConfig};

    use crate::settings::{self, english, tr};
    use crate::win32_secret;
    use crate::win_controller::{WinDirective, WinFocusInfo, WinKeyEvent, WinSession};

    /// Per-process random synthetic event nonce (initialized on startup via `envi_runtime`).
    static SYNTHETIC_TAG: AtomicUsize = AtomicUsize::new(0x4556_5253);
    /// Registered `TaskbarCreated` message ID so the V/E tray icon auto-recovers if Explorer restarts.
    static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
    /// Bản mở sau nhờ bản đang chạy hiện Cài đặt. Thông điệp riêng vì UIPI chặn WM_COMMAND từ quyền thấp.
    static OPEN_SETTINGS_MSG: AtomicU32 = AtomicU32::new(0);
    static QUIT_RIVALS: AtomicBool = AtomicBool::new(true);
    static TOGGLE_SOUND: AtomicBool = AtomicBool::new(false);
    /// Mutex "chỉ một bản chạy"; bộ cập nhật phải nhả trước khi mở bản mới.
    static INSTANCE_MUTEX: AtomicUsize = AtomicUsize::new(0);

    include!("win32_tray/ffi.rs");
    include!("win32_tray/updater.rs");
    include!("win32_tray/tray_helpers.rs");
    include!("win32_tray/hook.rs");
    include!("win32_tray/window.rs");
}
