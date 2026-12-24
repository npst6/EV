// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(unsafe_code)]

//! Panic-safe C-ABI FFI bridge for iOS `UIInputViewController` and Android JNI (`vietime_mobile.h`).

use std::ffi::{c_char, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use ime_protocol::{InputMethod, LayoutConfig, TonePlacement};

use std::sync::Mutex;

use crate::{MobileDirective, MobileKey, MobilePlatform, MobileSession};

#[derive(Debug)]
pub struct VietImeMobileHandle {
    session: Mutex<MobileSession>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VietImeMobileActionKind {
    NoOp = 0,
    PassThrough = 1,
    SetComposingText = 2,
    CommitText = 3,
    IosProxyDelta = 4,
    FinishComposing = 5,
}

#[repr(C)]
#[derive(Debug)]
pub struct VietImeMobileResult {
    pub kind: VietImeMobileActionKind,
    pub text_utf8: *mut c_char,
    pub delete_backward_count: usize,
    pub focus_epoch: u64,
    pub seq: u64,
}

impl VietImeMobileResult {
    const fn pass_through() -> Self {
        Self {
            kind: VietImeMobileActionKind::PassThrough,
            text_utf8: ptr::null_mut(),
            delete_backward_count: 0,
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

/// `platform`: 0 = Android, 1 = iOS Keyboard Extension.
#[no_mangle]
pub extern "C" fn vietime_mobile_new(
    platform: u8,
    method: u8,
    modern_tone: u8,
) -> *mut VietImeMobileHandle {
    let res = catch_unwind(|| {
        let plat = if platform == 1 {
            MobilePlatform::IosExtension
        } else {
            MobilePlatform::Android
        };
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
        Box::into_raw(Box::new(VietImeMobileHandle {
            session: Mutex::new(MobileSession::new(cfg, plat)),
        }))
    });
    res.unwrap_or(ptr::null_mut())
}

/// # Safety
/// `handle` must be NULL or a live pointer from `vietime_mobile_new` not yet freed.
#[no_mangle]
pub unsafe extern "C" fn vietime_mobile_free(handle: *mut VietImeMobileHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Exclusive ownership returned from iOS/Android host.
        unsafe { drop(Box::from_raw(handle)) };
    }));
}

/// # Safety
/// `ptr_str` must be NULL or returned by `vietime_mobile_on_tap`.
#[no_mangle]
pub unsafe extern "C" fn vietime_mobile_free_string(ptr_str: *mut c_char) {
    if ptr_str.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Allocated by `CString::into_raw`.
        unsafe { drop(CString::from_raw(ptr_str)) };
    }));
}

/// # Safety
/// `handle` must be NULL or a live pointer from `vietime_mobile_new`.
#[no_mangle]
pub unsafe extern "C" fn vietime_mobile_field_changed(
    handle: *mut VietImeMobileHandle,
    is_password_field: u8,
) -> u64 {
    if handle.is_null() {
        return 0;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle; interior `Mutex` prevents concurrent `&mut` aliasing UB.
        let h = unsafe { &*handle };
        let mut session = h.session.lock().unwrap_or_else(|e| e.into_inner());
        session.on_input_field_changed(is_password_field != 0)
    }));
    res.unwrap_or(0)
}

/// `key_kind`: 0 = Char(`unicode_scalar`), 1 = Backspace, 2 = Space, 3 = Return, 4 = RevertRaw.
///
/// # Safety
/// `handle` must be NULL or a live pointer from `vietime_mobile_new`.
#[no_mangle]
pub unsafe extern "C" fn vietime_mobile_on_tap(
    handle: *mut VietImeMobileHandle,
    key_kind: u8,
    unicode_scalar: u32,
    timestamp_ms: u64,
) -> VietImeMobileResult {
    if handle.is_null() {
        return VietImeMobileResult::pass_through();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle; interior `Mutex` prevents concurrent `&mut` aliasing UB.
        let h = unsafe { &*handle };
        let mut session = h.session.lock().unwrap_or_else(|e| e.into_inner());
        let key = match key_kind {
            1 => MobileKey::Backspace,
            2 => MobileKey::Space,
            3 => MobileKey::Return,
            4 => MobileKey::RevertRaw,
            _ => match char::from_u32(unicode_scalar) {
                Some(ch) => MobileKey::Char(ch),
                None => return VietImeMobileResult::pass_through(),
            },
        };
        match session.on_tap(key, timestamp_ms) {
            MobileDirective::NoOp => VietImeMobileResult {
                kind: VietImeMobileActionKind::NoOp,
                ..VietImeMobileResult::pass_through()
            },
            MobileDirective::PassThrough => VietImeMobileResult::pass_through(),
            MobileDirective::SetComposingText { text, epoch } => VietImeMobileResult {
                kind: VietImeMobileActionKind::SetComposingText,
                text_utf8: to_c_string_ptr(&text),
                delete_backward_count: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            MobileDirective::CommitText { text, epoch } => VietImeMobileResult {
                kind: VietImeMobileActionKind::CommitText,
                text_utf8: to_c_string_ptr(&text),
                delete_backward_count: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            MobileDirective::IosProxyDelta {
                delete_backward_count,
                insert_text,
                epoch,
            } => VietImeMobileResult {
                kind: VietImeMobileActionKind::IosProxyDelta,
                text_utf8: to_c_string_ptr(&insert_text),
                delete_backward_count,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            MobileDirective::FinishComposing { epoch } => VietImeMobileResult {
                kind: VietImeMobileActionKind::FinishComposing,
                text_utf8: ptr::null_mut(),
                delete_backward_count: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
        }
    }));
    res.unwrap_or_else(|_| VietImeMobileResult::pass_through())
}
