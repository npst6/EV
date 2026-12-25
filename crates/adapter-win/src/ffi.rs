// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(unsafe_code)]

//! Cầu nối C-ABI chống panic cho TSF COM DLL C++/WinRT trên Windows (`envi_win.h`).

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use ime_protocol::{InputMethod, KeyModifiers, LayoutConfig, TonePlacement};

use std::sync::Mutex;

use crate::win_controller::{WinDirective, WinFocusInfo, WinKeyEvent, WinSession};

#[derive(Debug)]
pub struct EnViWinHandle {
    session: Mutex<WinSession>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnViWinActionKind {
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
pub struct EnViWinResult {
    pub kind: EnViWinActionKind,
    pub text_utf8: *mut c_char,
    pub backspaces: usize,
    pub cursor_chars: usize,
    pub focus_epoch: u64,
    pub seq: u64,
}

impl EnViWinResult {
    const fn pass_through() -> Self {
        Self {
            kind: EnViWinActionKind::PassThrough,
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
pub extern "C" fn envi_win_new(method: u8, modern_tone: u8) -> *mut EnViWinHandle {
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
        Box::into_raw(Box::new(EnViWinHandle {
            session: Mutex::new(WinSession::new(cfg)),
        }))
    });
    res.unwrap_or(ptr::null_mut())
}

/// Giải phóng tay cầm phiên tạo từ `envi_win_new`. An toàn khi truyền NULL.
///
/// # Safety
/// `handle` phải là NULL hoặc con trỏ sống từ `envi_win_new` chưa bị giải phóng.
#[no_mangle]
pub unsafe extern "C" fn envi_win_free(handle: *mut EnViWinHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Quyền sở hữu độc quyền được trả lại từ tầng C++ về Rust để giải phóng.
        unsafe { drop(Box::from_raw(handle)) };
    }));
}

/// Giải phóng chuỗi UTF-8 trả về từ `envi_win_handle_key`.
///
/// # Safety
/// `ptr_str` phải là NULL hoặc con trỏ chuỗi từng cấp phát bởi `to_c_string_ptr`.
#[no_mangle]
pub unsafe extern "C" fn envi_win_free_string(ptr_str: *mut c_char) {
    if ptr_str.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Chuỗi được cấp phát bởi `CString::into_raw` trong `to_c_string_ptr`.
        unsafe { drop(CString::from_raw(ptr_str)) };
    }));
}

/// Báo cho phiên biết cửa sổ/ô nhập đang tập trung trên Windows vừa thay đổi.
///
/// # Safety
/// `handle` phải là NULL hoặc con trỏ sống; các chuỗi C khác NULL phải kết thúc bằng NUL.
#[no_mangle]
pub unsafe extern "C" fn envi_win_focus_changed(
    handle: *mut EnViWinHandle,
    hwnd: u64,
    process_utf8: *const c_char,
    class_utf8: *const c_char,
    tsf_available: u8,
) -> u64 {
    if handle.is_null() {
        return 0;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Con trỏ đã kiểm khác NULL; `Mutex` bên trong ngăn hoàn toàn tranh chấp `&mut`.
        let h = unsafe { &*handle };
        let mut session = h.session.lock().unwrap_or_else(|e| e.into_inner());
        let process_name = if process_utf8.is_null() {
            String::new()
        } else {
            // SAFETY: Chuỗi C đã kiểm khác NULL và kết thúc NUL.
            unsafe { CStr::from_ptr(process_utf8) }
                .to_string_lossy()
                .into_owned()
        };
        let class_name = if class_utf8.is_null() {
            String::new()
        } else {
            // SAFETY: Chuỗi C đã kiểm khác NULL và kết thúc NUL.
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

/// Xử lý một sự kiện phím Win32 và trả về chỉ thị C-ABI `EnViWinResult`.
///
/// # Safety
/// `handle` phải là NULL hoặc con trỏ sống hợp lệ từ `envi_win_new`.
#[no_mangle]
pub unsafe extern "C" fn envi_win_handle_key(
    handle: *mut EnViWinHandle,
    scan_code: u16,
    virtual_key: u16,
    unicode_scalar: u32,
    modifier_bits: u8,
    timestamp_ms: u64,
    rtt_ms: u32,
    is_synthetic: u8,
) -> EnViWinResult {
    if handle.is_null() {
        return EnViWinResult::pass_through();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Con trỏ đã kiểm khác NULL; `Mutex` bên trong ngăn hoàn toàn tranh chấp `&mut`.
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
            WinDirective::PassThrough => EnViWinResult::pass_through(),
            WinDirective::HandledNoOp => EnViWinResult {
                kind: EnViWinActionKind::HandledNoOp,
                ..EnViWinResult::pass_through()
            },
            WinDirective::TsfUpdateComposition {
                text,
                cursor_chars,
                epoch,
            } => EnViWinResult {
                kind: EnViWinActionKind::TsfUpdateComposition,
                text_utf8: to_c_string_ptr(&text),
                backspaces: 0,
                cursor_chars,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::TsfCommitComposition { text, epoch } => EnViWinResult {
                kind: EnViWinActionKind::TsfCommitComposition,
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
            } => EnViWinResult {
                kind: EnViWinActionKind::LegacySendInput,
                text_utf8: to_c_string_ptr(&text),
                backspaces,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::SafeCommitUnicode { text, epoch } => EnViWinResult {
                kind: EnViWinActionKind::SafeCommitUnicode,
                text_utf8: to_c_string_ptr(&text),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::ResetWord { epoch, .. } => EnViWinResult {
                kind: EnViWinActionKind::ResetWord,
                text_utf8: ptr::null_mut(),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::UipiElevatedPassThrough { .. } => EnViWinResult {
                kind: EnViWinActionKind::UipiElevatedPassThrough,
                ..EnViWinResult::pass_through()
            },
            WinDirective::YieldToApp {
                process_name,
                epoch,
                ..
            } => EnViWinResult {
                kind: EnViWinActionKind::YieldToApp,
                text_utf8: to_c_string_ptr(&process_name),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: epoch.focus_epoch,
                seq: epoch.seq,
            },
            WinDirective::ClipboardPaste(plan) => EnViWinResult {
                kind: EnViWinActionKind::SafeCommitUnicode,
                text_utf8: to_c_string_ptr(&plan.text),
                backspaces: 0,
                cursor_chars: 0,
                focus_epoch: plan.epoch.focus_epoch,
                seq: plan.epoch.seq,
            },
        }
    }));
    res.unwrap_or_else(|_| EnViWinResult::pass_through())
}
