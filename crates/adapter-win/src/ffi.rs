// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(unsafe_code)]

//! Panic-safe C-ABI bridge for Windows C++/WinRT TSF COM DLL host (`vietime_win.h`).

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use ime_protocol::{InputMethod, KeyModifiers, LayoutConfig, TonePlacement};

use std::sync::Mutex;

use crate::win_controller::{WinDirective, WinFocusInfo, WinKeyEvent, WinSession};

#[derive(Debug)]
pub struct VietImeWinHandle {
    session: Mutex<WinSession>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VietImeWinActionKind {
    PassThrough = 0,
    HandledNoOp = 1,
    TsfUpdateComposition = 2,
    TsfCommitComposition = 3,
    LegacySendInput = 4,
    SafeCommitUnicode = 5,
    ResetWord = 6,
    UipiElevatedPassThrough = 7,
    YieldToApp = 8,
}

#[repr(C)]
#[derive(Debug)]
pub struct VietImeWinResult {
    pub kind: VietImeWinActionKind,
    pub text_utf8: *mut c_char,
    pub backspaces: usize,
    pub cursor_chars: usize,
    pub focus_epoch: u64,
    pub seq: u64,
}

impl VietImeWinResult {
    const fn pass_through() -> Self {
        Self {
            kind: VietImeWinActionKind::PassThrough,
            text_utf8: ptr::null_mut(),
            backspaces: 0,
            cursor_chars: 0,
            focus_epoch: 0,
            seq: 0,
        }
    }
}

fn to_c_string_ptr(text: &str) -> *mut c_char {
    let sanitized: String = text.chars().filter(|&c| c != '\0').collect();
    match CString::new(sanitized) {
        Ok(c) => c.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn vietime_win_new(method: u8, modern_tone: u8) -> *mut VietImeWinHandle {
    let res = catch_unwind(|| {
        let cfg = LayoutConfig {
            method: match method {
                1 => InputMethod::Vni,
                2 => InputMethod::Viqr,
                _ => InputMethod::Telex,
            },
            tone_placement: if modern_tone == 0 {
                TonePlacement::Classic
            } else {
                TonePlacement::Modern
            },
            ..LayoutConfig::default()
        };
        Box::into_raw(Box::new(VietImeWinHandle {
            session: Mutex::new(WinSession::new(cfg)),
        }))
    });
    res.unwrap_or(ptr::null_mut())
}

/// # Safety
/// `handle` must be NULL or a live pointer from `vietime_win_new` not yet freed.
#[no_mangle]
pub unsafe extern "C" fn vietime_win_free(handle: *mut VietImeWinHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Exclusive ownership transferred back from C++ host.
        unsafe { drop(Box::from_raw(handle)) };
    }));
}

/// # Safety
/// `ptr_str` must be NULL or a string pointer returned by `vietime_win_handle_key`.
#[no_mangle]
pub unsafe extern "C" fn vietime_win_free_string(ptr_str: *mut c_char) {
    if ptr_str.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Allocated by `CString::into_raw` in `to_c_string_ptr`.
        unsafe { drop(CString::from_raw(ptr_str)) };
    }));
}

/// # Safety
/// `handle` must be NULL or valid live pointer; non-null C strings must be NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn vietime_win_focus_changed(
    handle: *mut VietImeWinHandle,
    hwnd: u64,
    process_utf8: *const c_char,
    class_utf8: *const c_char,
    tsf_available: u8,
) -> u64 {
    if handle.is_null() {
        return 0;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle; interior `Mutex` prevents concurrent `&mut` aliasing UB.
        let h = unsafe { &*handle };
        let mut session = h.session.lock().unwrap_or_else(|e| e.into_inner());
        let process_name = if process_utf8.is_null() {
            String::new()
        } else {
            // SAFETY: Non-null NUL-terminated C string.
            unsafe { CStr::from_ptr(process_utf8) }
                .to_string_lossy()
                .into_owned()
        };
        let class_name = if class_utf8.is_null() {
            String::new()
        } else {
            // SAFETY: Non-null NUL-terminated C string.
            unsafe { CStr::from_ptr(class_utf8) }
                .to_string_lossy()
                .into_owned()
        };
        session.on_focus_changed(&WinFocusInfo {
            hwnd,
            process_name,
            class_name,
            tsf_available: tsf_available != 0,
        })
    }));
    res.unwrap_or(0)
}

/// # Safety
/// `handle` must be NULL or a valid live pointer from `vietime_win_new`.
#[no_mangle]
pub unsafe extern "C" fn vietime_win_handle_key(
    handle: *mut VietImeWinHandle,
    scan_code: u16,
    virtual_key: u16,
    unicode_scalar: u32,
    modifier_bits: u8,
    timestamp_ms: u64,
    rtt_ms: u32,
    is_synthetic: u8,
) -> VietImeWinResult {
    if handle.is_null() {
        return VietImeWinResult::pass_through();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle; interior `Mutex` prevents concurrent `&mut` aliasing UB.
        let h = unsafe { &*handle };
        let mut session = h.session.lock().unwrap_or_else(|e| e.into_inner());
        let ev = WinKeyEvent {
            scan_code,
            virtual_key,
            unicode_char: if unicode_scalar == 0 {
                None
            } else {
                char::from_u32(unicode_scalar)
            },
            modifiers: KeyModifiers {
                shift: (modifier_bits & 1) != 0,
                ctrl: (modifier_bits & 2) != 0,
                alt: (modifier_bits & 4) != 0,
                meta: (modifier_bits & 8) != 0,
            },
            timestamp_ms,
            rtt_ms,
            is_synthetic: is_synthetic != 0,
        };
        match session.handle_key(&ev) {
            WinDirective::PassThrough => VietImeWinResult::pass_through(),
            WinDirective::HandledNoOp => VietImeWinResult {
                kind: VietImeWinActionKind::HandledNoOp,
                ..VietImeWinResult::pass_through()
            },
            WinDirective::TsfUpdateComposition {
                text,
                cursor_chars,
                epoch,
            } => VietImeWinResult {
                kind: VietImeWinActionKind::TsfUpdateComposition,
                text_utf8: to_c_string_ptr(&text),
                backspaces: 0,
                cursor_chars,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::TsfCommitComposition { text, epoch } => VietImeWinResult {
                kind: VietImeWinActionKind::TsfCommitComposition,
                text_utf8: to_c_string_ptr(&text),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::LegacySendInput {
                backspaces,
                text,
                epoch,
            } => VietImeWinResult {
                kind: VietImeWinActionKind::LegacySendInput,
                text_utf8: to_c_string_ptr(&text),
                backspaces,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::SafeCommitUnicode { text, epoch } => VietImeWinResult {
                kind: VietImeWinActionKind::SafeCommitUnicode,
                text_utf8: to_c_string_ptr(&text),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::ResetWord { epoch, .. } => VietImeWinResult {
                kind: VietImeWinActionKind::ResetWord,
                text_utf8: ptr::null_mut(),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::UipiElevatedPassThrough { .. } => VietImeWinResult {
                kind: VietImeWinActionKind::UipiElevatedPassThrough,
                ..VietImeWinResult::pass_through()
            },
            WinDirective::YieldToApp {
                process_name,
                epoch,
                ..
            } => VietImeWinResult {
                kind: VietImeWinActionKind::YieldToApp,
                text_utf8: to_c_string_ptr(&process_name),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::ClipboardPaste(plan) => VietImeWinResult {
                kind: VietImeWinActionKind::SafeCommitUnicode,
                text_utf8: to_c_string_ptr(&plan.text),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: plan.epoch.focus_epoch,
                seq: plan.epoch.seq,
            },
        }
    }));
    res.unwrap_or_else(|_| VietImeWinResult::pass_through())
}
