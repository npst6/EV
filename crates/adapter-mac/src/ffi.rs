// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(unsafe_code)]

//! Panic-safe C-ABI FFI bridge for linking `adapter-mac` into a Swift / Objective-C
//! macOS `IMKInputController` bundle (`libadapter_mac.a` / `libadapter_mac.dylib`).
//!
//! Safety guarantees:
//! - Every `extern "C"` entry point wraps execution in `std::panic::catch_unwind` so a Rust
//!   panic can NEVER unwind across FFI into Objective-C/Swift.
//! - All raw pointer parameters are null-checked before dereferencing.
//! - Strings returned to C/Swift MUST be freed via `envi_mac_free_string`.

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::sync::Mutex;

use ime_protocol::{ConflictSignal, InputMethod, LayoutConfig, TonePlacement};

use crate::imk_controller::{MacImkDirective, MacImkSession, MacKeyEvent};

/// Trả 1 khi bản cập nhật mang chữ ký của khóa phát hành và đúng mã băm; mọi lỗi trả 0.
///
/// # Safety
/// Chuỗi phải là UTF-8 kết thúc NUL; `sums`/`sig` phải trỏ tới đủ số byte đã khai.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_verify_update(
    tag: *const c_char,
    sums: *const u8,
    sums_len: usize,
    sig: *const u8,
    sig_len: usize,
    asset: *const c_char,
    sha_hex: *const c_char,
) -> u8 {
    if tag.is_null() || sums.is_null() || sig.is_null() || asset.is_null() || sha_hex.is_null() {
        return 0;
    }
    let ok = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Con trỏ đã kiểm khác NULL; bên gọi bảo đảm độ dài và kết thúc NUL.
        unsafe {
            let text = |p| CStr::from_ptr(p).to_str().unwrap_or("");
            envi_runtime::verify_update(
                &envi_runtime::UPDATE_PUBLIC_KEY,
                text(tag),
                std::slice::from_raw_parts(sums, sums_len),
                std::slice::from_raw_parts(sig, sig_len),
                text(asset),
                text(sha_hex),
            )
        }
    }));
    u8::from(ok.unwrap_or(false))
}

/// Opaque session handle owned by Swift/ObjC `IMKInputController`.
/// Interior `Mutex` guarantees zero `&mut` aliasing UB even if host threads call concurrently.
#[derive(Debug)]
pub struct EnViMacHandle {
    session: Mutex<MacImkSession>,
}

impl EnViMacHandle {
    #[inline]
    fn with_session<R>(&self, f: impl FnOnce(&mut MacImkSession) -> R) -> R {
        let mut guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }
}

/// C-ABI directive kind returned by `envi_mac_handle_key`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnViMacActionKind {
    PassThrough = 0,
    HandledNoOp = 1,
    SetMarkedText = 2,
    InsertText = 3,
    UnmarkText = 4,
    YieldToApp = 5,
}

/// C-ABI result struct returned by `envi_mac_handle_key` and `envi_mac_report_conflict`.
#[repr(C)]
#[derive(Debug)]
pub struct EnViMacResult {
    pub kind: EnViMacActionKind,
    /// Heap-allocated UTF-8 NUL-terminated string (or NULL). Caller MUST free via `envi_mac_free_string`.
    pub text_utf8: *mut c_char,
    pub backspaces: usize,
    pub cursor_chars: usize,
    pub focus_epoch: u64,
    pub seq: u64,
}

impl EnViMacResult {
    const fn pass_through() -> Self {
        Self {
            kind: EnViMacActionKind::PassThrough,
            text_utf8: ptr::null_mut(),
            backspaces: 0,
            cursor_chars: 0,
            focus_epoch: 0,
            seq: 0,
        }
    }
}

fn to_c_string_ptr(text: &str) -> *mut c_char {
    // Strip interior NUL bytes defensively so `CString::new` never fails on arbitrary input.
    let sanitized: String = text.chars().filter(|&c| c != '\0').collect();
    match CString::new(sanitized) {
        Ok(cstr) => cstr.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

fn directive_to_ffi(directive: MacImkDirective) -> EnViMacResult {
    match directive {
        MacImkDirective::PassThrough => EnViMacResult::pass_through(),
        MacImkDirective::HandledNoOp => EnViMacResult {
            kind: EnViMacActionKind::HandledNoOp,
            text_utf8: ptr::null_mut(),
            backspaces: 0,
            cursor_chars: 0,
            focus_epoch: 0,
            seq: 0,
        },
        MacImkDirective::SetMarkedText {
            text,
            cursor_chars,
            epoch,
        } => EnViMacResult {
            kind: EnViMacActionKind::SetMarkedText,
            text_utf8: to_c_string_ptr(&text),
            backspaces: 0,
            cursor_chars,
            focus_epoch: epoch.focus_epoch,
            seq: epoch.seq,
        },
        MacImkDirective::InsertText {
            backspaces,
            text,
            epoch,
        } => EnViMacResult {
            kind: EnViMacActionKind::InsertText,
            text_utf8: to_c_string_ptr(&text),
            backspaces,
            cursor_chars: 0,
            focus_epoch: epoch.focus_epoch,
            seq: epoch.seq,
        },
        MacImkDirective::UnmarkText { epoch, .. } => EnViMacResult {
            kind: EnViMacActionKind::UnmarkText,
            text_utf8: ptr::null_mut(),
            backspaces: 0,
            cursor_chars: 0,
            focus_epoch: epoch.focus_epoch,
            seq: epoch.seq,
        },
        MacImkDirective::YieldToApp {
            bundle_id, epoch, ..
        } => EnViMacResult {
            kind: EnViMacActionKind::YieldToApp,
            text_utf8: to_c_string_ptr(&bundle_id),
            backspaces: 0,
            cursor_chars: 0,
            focus_epoch: epoch.focus_epoch,
            seq: epoch.seq,
        },
    }
}

/// Create a new macOS IMK session.
/// `method`: 0 = Telex, 1 = VNI, 2 = VIQR.
/// `modern_tone`: non-zero = Modern (`hoà`), 0 = Classic (`hòa`).
#[no_mangle]
pub extern "C" fn envi_mac_new(method: u8, modern_tone: u8) -> *mut EnViMacHandle {
    let res = catch_unwind(|| {
        let input_method = match method {
            1 => InputMethod::Vni,
            2 => InputMethod::Viqr,
            _ => InputMethod::Telex,
        };
        let tone_placement = if modern_tone == 0 {
            TonePlacement::Classic
        } else {
            TonePlacement::Modern
        };
        let mut cfg = core_ime::HardwareTuning::detect().apply_to_config(LayoutConfig::default());
        cfg.method = input_method;
        cfg.tone_placement = tone_placement;
        Box::into_raw(Box::new(EnViMacHandle {
            session: Mutex::new(MacImkSession::new(cfg)),
        }))
    });
    res.unwrap_or(ptr::null_mut())
}

/// Destroy a session created by `envi_mac_new`. Safe to call with NULL.
///
/// # Safety
/// `handle` must be either NULL or a valid pointer previously returned by `envi_mac_new`
/// that has not yet been freed, with no concurrent access from another thread.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_free(handle: *mut EnViMacHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` was allocated by `Box::into_raw` in `envi_mac_new`
        // and caller transfers exclusive ownership back to Rust for deallocation.
        unsafe {
            drop(Box::from_raw(handle));
        }
    }));
}

/// Enable or disable controlled `LegacyInject` mode (for Menu-Bar `CGEventTap` host).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new`.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_legacy_mode(handle: *mut EnViMacHandle, enabled: u8) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle with exclusive single-thread access.
        let h = unsafe { &*handle };
        h.with_session(|s| s.set_legacy_inject_mode(enabled != 0));
    }));
}

/// Update input method (`0 = Telex`, `1 = VNI`, `2 = VIQR`), tone placement (`0 = Classic`, non-zero = Modern),
/// and Smart Restore (`0 = off`, non-zero = on).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_smart_restore(handle: *mut EnViMacHandle, enabled: u8) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle with exclusive single-thread access.
        let h = unsafe { &*handle };
        h.with_session(|s| {
            let mut cfg = s.engine().config().clone();
            cfg.smart_restore = enabled != 0;
            s.set_config(cfg);
        });
    }));
}

/// Convert Vietnamese text charset (`0 = Unicode->TCVN3`, `1 = TCVN3->Unicode`, `2 = Unicode->VNI Windows`).
/// Caller MUST free returned string via `envi_mac_free_string`.
///
/// # Safety
/// `text_utf8` must be NULL or a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_convert_charset(
    text_utf8: *const c_char,
    mode: u8,
) -> *mut c_char {
    if text_utf8.is_null() {
        return ptr::null_mut();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null NUL-terminated C string.
        let input = unsafe { CStr::from_ptr(text_utf8) }.to_string_lossy();
        let converted = core_ime::transform_vietnamese_text(&input, mode);
        to_c_string_ptr(&converted)
    }));
    res.unwrap_or(ptr::null_mut())
}

/// Update input method (`0 = Telex`, `1 = VNI`, `2 = VIQR`) and tone placement (`0 = Classic`, non-zero = Modern).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_config(
    handle: *mut EnViMacHandle,
    method: u8,
    modern_tone: u8,
) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access on the IMK main thread.
        let h = unsafe { &*handle };
        let input_method = match method {
            1 => InputMethod::Vni,
            2 => InputMethod::Viqr,
            _ => InputMethod::Telex,
        };
        let tone_placement = if modern_tone == 0 {
            TonePlacement::Classic
        } else {
            TonePlacement::Modern
        };
        h.with_session(|s| {
            let mut cfg = s.engine().config().clone();
            cfg.method = input_method;
            cfg.tone_placement = tone_placement;
            s.set_config(cfg);
        });
    }));
}

/// Set Remote Desktop / VM commit policy (`0` = PassThroughToRemote, `1` = LocalSafeCommit).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_remote_policy(handle: *mut EnViMacHandle, policy: u8) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access.
        let h = unsafe { &*handle };
        h.with_session(|s| {
            let mut cfg = s.engine().config().clone();
            cfg.remote_policy = if policy == 1 {
                ime_protocol::RemoteCommitPolicy::LocalSafeCommit
            } else {
                ime_protocol::RemoteCommitPolicy::PassThroughToRemote
            };
            s.set_config(cfg);
        });
    }));
}

/// Enable or disable deterministic Vietnamese fast-typing Auto-Correct (`0` = off, non-zero = on).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_auto_correct(handle: *mut EnViMacHandle, enabled: u8) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access.
        let h = unsafe { &*handle };
        h.with_session(|s| {
            let mut cfg = s.engine().config().clone();
            cfg.auto_correct = enabled != 0;
            s.set_config(cfg);
        });
    }));
}

/// Bật / tắt viết hoa đầu câu (mặc định tắt).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_auto_capitalize(handle: *mut EnViMacHandle, enabled: u8) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access.
        let h = unsafe { &*handle };
        h.with_session(|s| {
            let mut cfg = s.engine().config().clone();
            cfg.auto_capitalize = enabled != 0;
            s.set_config(cfg);
        });
    }));
}

/// Bật / tắt gõ nhanh (mặc định tắt).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_quick_typing(handle: *mut EnViMacHandle, enabled: u8) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access.
        let h = unsafe { &*handle };
        h.with_session(|s| {
            let mut cfg = s.engine().config().clone();
            cfg.quick_typing = enabled != 0;
            s.set_config(cfg);
        });
    }));
}

/// Đang ở tiếng Anh nhưng vẫn bung gõ tắt: chữ giữ nguyên, không đặt dấu.
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_macros_only(handle: *mut EnViMacHandle, enabled: u8) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access.
        let h = unsafe { &*handle };
        h.with_session(|s| {
            let mut cfg = s.engine().config().clone();
            cfg.macros_only = enabled != 0;
            s.set_config(cfg);
        });
    }));
}

/// Đoạn chữ đứng trước con trỏ, đọc từ ô nhập sau khi con trỏ nhảy chỗ. Chỉ nằm trong RAM.
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
/// `text_utf8` must be NULL or a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_recall_text(
    handle: *mut EnViMacHandle,
    text_utf8: *const c_char,
) {
    if handle.is_null() || text_utf8.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access.
        let h = unsafe { &*handle };
        // SAFETY: Non-null NUL-terminated C string valid for the duration of this call.
        if let Ok(text) = unsafe { CStr::from_ptr(text_utf8) }.to_str() {
            h.with_session(|s| s.recall_text_before_caret(text));
        }
    }));
}

/// Trả về 1 khi đây là nhịp lặp do giữ phím lỡ tay và phải bỏ đi.
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_is_key_slip(
    handle: *mut EnViMacHandle,
    key_code: u16,
    timestamp_ms: u64,
    is_repeat: u8,
) -> u8 {
    if handle.is_null() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access.
        let h = unsafe { &*handle };
        let mut slip = false;
        h.with_session(|s| slip = s.is_key_slip(u32::from(key_code), timestamp_ms, is_repeat != 0));
        u8::from(slip)
    }))
    .unwrap_or(0)
}

/// Free a UTF-8 string returned inside `EnViMacResult::text_utf8`. Safe to call with NULL.
///
/// # Safety
/// `ptr_str` must be either NULL or a pointer previously returned in `EnViMacResult::text_utf8`
/// that has not yet been freed.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_free_string(ptr_str: *mut c_char) {
    if ptr_str.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `ptr_str` was created by `CString::into_raw` inside `to_c_string_ptr`.
        unsafe {
            drop(CString::from_raw(ptr_str));
        }
    }));
}

/// Notify the session that the active macOS client or focus changed; returns new `focus_epoch`.
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
/// Non-null `bundle_id_utf8` / `client_class_utf8` must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_focus_changed(
    handle: *mut EnViMacHandle,
    bundle_id_utf8: *const c_char,
    client_class_utf8: *const c_char,
) -> u64 {
    if handle.is_null() {
        return 0;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access on the IMK main thread.
        let h = unsafe { &*handle };
        let bundle = if bundle_id_utf8.is_null() {
            ""
        } else {
            // SAFETY: Non-null NUL-terminated C string valid for the duration of this call.
            unsafe { CStr::from_ptr(bundle_id_utf8) }
                .to_str()
                .unwrap_or("")
        };
        let class_name = if client_class_utf8.is_null() {
            ""
        } else {
            // SAFETY: Non-null NUL-terminated C string valid for the duration of this call.
            unsafe { CStr::from_ptr(client_class_utf8) }
                .to_str()
                .unwrap_or("")
        };
        h.with_session(|s| s.on_focus_changed(bundle, class_name))
    }));
    res.unwrap_or(0)
}

/// Process a macOS `NSEvent` keystroke.
/// `unicode_scalar`: Unicode code point (0 if none).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_handle_key(
    handle: *mut EnViMacHandle,
    key_code: u16,
    modifier_flags: u64,
    unicode_scalar: u32,
    timestamp_ms: u64,
    rtt_ms: u32,
    is_synthetic: u8,
) -> EnViMacResult {
    if handle.is_null() {
        return EnViMacResult::pass_through();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access on the IMK main thread.
        let h = unsafe { &*handle };
        let unicode_char = if unicode_scalar == 0 {
            None
        } else {
            char::from_u32(unicode_scalar)
        };
        let ev = MacKeyEvent {
            key_code,
            modifier_flags,
            unicode_char,
            timestamp_ms,
            rtt_ms,
            is_synthetic: is_synthetic != 0,
        };
        directive_to_ffi(h.with_session(|s| s.handle_key(&ev)))
    }));
    res.unwrap_or_else(|_| EnViMacResult::pass_through())
}

/// Report a client conflict (`1 = PreeditOverlap`, `2 = DuplicateChar`, `3 = SwallowedTone`).
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_report_conflict(
    handle: *mut EnViMacHandle,
    conflict_code: u8,
) -> EnViMacResult {
    if handle.is_null() {
        return EnViMacResult::pass_through();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null and caller guarantees exclusive mutable access on the IMK main thread.
        let h = unsafe { &*handle };
        let signal = match conflict_code {
            1 => ConflictSignal::PreeditOverlap,
            2 => ConflictSignal::DuplicateChar,
            3 => ConflictSignal::SwallowedTone,
            _ => ConflictSignal::None,
        };
        directive_to_ffi(h.with_session(|s| s.report_conflict(signal)))
    }));
    res.unwrap_or_else(|_| EnViMacResult::pass_through())
}

/// Export redacted ring-buffer diagnostics as JSON (`NULL` on invalid handle).
/// Caller MUST free returned string via `envi_mac_free_string`.
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_export_diagnostics_json(
    handle: *mut EnViMacHandle,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` is non-null with exclusive single-thread IMK access.
        let h = unsafe { &*handle };
        to_c_string_ptr(&h.with_session(|s| s.export_diagnostics_json()))
    }));
    res.unwrap_or(ptr::null_mut())
}

/// Lấy đoạn gõ gần nhất (rồi xóa khỏi RAM) để ghi ra tệp khi người dùng bấm lưu; NULL nếu trống.
/// Bên gọi phải trả chuỗi qua `envi_mac_free_string`.
///
/// # Safety
/// `handle` phải NULL hoặc còn sống và không bị gọi song song.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_take_typing_report(handle: *mut EnViMacHandle) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `handle` đã kiểm khác NULL.
        let h = unsafe { &*handle };
        let report = h.with_session(|s| {
            let report = s.typing_report();
            s.clear_typing_log();
            report
        });
        if report.is_empty() {
            ptr::null_mut()
        } else {
            to_c_string_ptr(&report)
        }
    }));
    res.unwrap_or(ptr::null_mut())
}

/// Add an offline macro (`trigger` -> `replacement`) bounded by `max_dict_bytes`.
/// Returns `1` on success, `0` on failure / RAM limit exceeded.
///
/// # Safety
/// `handle` must be NULL or live; `trigger_utf8` and `replacement_utf8` must be valid NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_add_macro(
    handle: *mut EnViMacHandle,
    trigger_utf8: *const c_char,
    replacement_utf8: *const c_char,
) -> u8 {
    if handle.is_null() || trigger_utf8.is_null() || replacement_utf8.is_null() {
        return 0;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle and NUL-terminated C strings.
        let h = unsafe { &*handle };
        let trigger = unsafe { CStr::from_ptr(trigger_utf8) }
            .to_string_lossy()
            .into_owned();
        let replacement = unsafe { CStr::from_ptr(replacement_utf8) }
            .to_string_lossy()
            .into_owned();
        u8::from(
            h.with_session(|s| s.engine_mut().dictionary_mut().insert(trigger, replacement))
                .is_ok(),
        )
    }));
    res.unwrap_or(0)
}

/// Clear all macros from the live engine so deleted entries take effect immediately.
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_clear_macros(handle: *mut EnViMacHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle with exclusive single-thread access.
        let h = unsafe { &*handle };
        h.with_session(|s| s.engine_mut().dictionary_mut().clear());
    }));
}

/// Enable or disable Telex extended standalone `w` -> `ư`.
///
/// # Safety
/// `handle` must be NULL or a valid live pointer from `envi_mac_new` with exclusive access.
#[no_mangle]
pub unsafe extern "C" fn envi_mac_set_w_standalone_u_horn(handle: *mut EnViMacHandle, enabled: u8) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Non-null live handle with exclusive single-thread access.
        let h = unsafe { &*handle };
        h.with_session(|s| {
            let mut cfg = s.engine().config().clone();
            cfg.w_standalone_u_horn = enabled != 0;
            s.set_config(cfg);
        });
    }));
}
