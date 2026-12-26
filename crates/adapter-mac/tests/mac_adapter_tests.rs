// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::ffi::{CStr, CString};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use adapter_mac::ffi::{
    envi_mac_focus_changed, envi_mac_free, envi_mac_free_string, envi_mac_handle_key, envi_mac_new,
    envi_mac_report_conflict, EnViMacActionKind,
};
use adapter_mac::imk_controller::{
    KVK_DELETE, KVK_ESCAPE, KVK_SPACE, NS_MOD_CONTROL, NS_MOD_OPTION,
};
use adapter_mac::{
    is_remote_desktop_bundle, is_secure_event_input_enabled, MacImkDirective, MacImkSession,
    MacKeyEvent, SecureInputDetector,
};
use ime_protocol::{ConflictSignal, LayoutConfig, ResetReason};

#[derive(Debug, Clone)]
struct MockSecureInput {
    enabled: Arc<AtomicBool>,
}

impl SecureInputDetector for MockSecureInput {
    fn is_secure_input_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
}

fn char_event(ch: char, ts: u64) -> MacKeyEvent {
    MacKeyEvent {
        key_code: 0,
        modifier_flags: 0,
        unicode_char: Some(ch),
        timestamp_ms: ts,
        rtt_ms: 4,
        is_synthetic: false,
    }
}

#[test]
fn imk_session_composes_marked_text_and_commits_on_space() {
    let secure = Arc::new(AtomicBool::new(false));
    let mut session =
        MacImkSession::with_detector(LayoutConfig::default(), MockSecureInput { enabled: secure });
    let epoch = session.on_focus_changed("com.apple.TextEdit", "NSTextView");
    assert_eq!(epoch, 2);

    let mut last = MacImkDirective::PassThrough;
    for (i, ch) in "vieetj".chars().enumerate() {
        last = session.handle_key(&char_event(ch, (i as u64 + 1) * 15));
    }
    assert!(matches!(
        last,
        MacImkDirective::SetMarkedText { ref text, cursor_chars: 4, .. } if text == "việt"
    ));

    // Space commits atomically via InsertText (0 backspaces)
    let commit = session.handle_key(&MacKeyEvent {
        key_code: KVK_SPACE,
        modifier_flags: 0,
        unicode_char: Some(' '),
        timestamp_ms: 200,
        rtt_ms: 4,
        is_synthetic: false,
    });
    assert!(matches!(
        commit,
        MacImkDirective::InsertText { ref text, .. } if text == "việt "
    ));
    assert_eq!(session.current_preedit(), "");
}

#[test]
fn imk_session_respects_secure_event_input_and_focus_epoch_reset() {
    let secure = Arc::new(AtomicBool::new(false));
    let mut session = MacImkSession::with_detector(
        LayoutConfig::default(),
        MockSecureInput {
            enabled: Arc::clone(&secure),
        },
    );
    let _ = session.on_focus_changed("com.apple.Safari", "WKWebView");
    let _ = session.handle_key(&char_event('v', 10));
    let _ = session.handle_key(&char_event('i', 20));
    assert_eq!(session.current_preedit(), "vi");

    // Password field activates macOS Secure Event Input mid-session
    secure.store(true, Ordering::SeqCst);
    let dir = session.handle_key(&char_event('e', 30));
    assert_eq!(dir, MacImkDirective::PassThrough);
    assert_eq!(session.current_preedit(), "");

    // Leaving password field restores normal composition on next focus change
    secure.store(false, Ordering::SeqCst);
    let e2 = session.on_focus_changed("com.apple.Notes", "ICTextView");
    assert!(e2 > 2);
    let dir2 = session.handle_key(&char_event('a', 40));
    assert!(matches!(
        dir2,
        MacImkDirective::SetMarkedText { ref text, .. } if text == "a"
    ));
}

#[test]
fn imk_session_auto_switches_remote_desktop_to_safe_commit_and_handles_hotkeys() {
    assert!(is_remote_desktop_bundle("com.microsoft.rdc.macos"));
    assert!(is_remote_desktop_bundle("com.carriez.rustdesk"));
    assert!(is_remote_desktop_bundle("com.carriez.flutter_hbb"));
    assert!(is_remote_desktop_bundle("com.philandro.anydesk"));
    assert!(is_remote_desktop_bundle("com.custom.RemoteDesktopClient"));
    assert!(!is_remote_desktop_bundle("com.apple.TextEdit"));

    let secure = Arc::new(AtomicBool::new(false));
    let mut session =
        MacImkSession::with_detector(LayoutConfig::default(), MockSecureInput { enabled: secure });
    let _ = session.on_focus_changed("com.microsoft.rdc.macos", "RDPView");

    // Default policy (PassThroughToRemote): yields raw keys so remote host's IME never double-processes
    assert_eq!(
        session.handle_key(&char_event('a', 10)),
        MacImkDirective::PassThrough
    );

    // Opt-in LocalSafeCommit (for clean remote hosts without Vietnamese IME)
    session.set_config(LayoutConfig {
        remote_policy: ime_protocol::RemoteCommitPolicy::LocalSafeCommit,
        ..LayoutConfig::default()
    });

    // In SafeCommit mode, mid-word keystrokes buffer as HandledNoOp until Space emits InsertText
    for (i, ch) in "vieetj".chars().enumerate() {
        let d = session.handle_key(&char_event(ch, (i as u64 + 1) * 10));
        assert_eq!(d, MacImkDirective::HandledNoOp);
    }
    let commit = session.handle_key(&MacKeyEvent {
        key_code: KVK_SPACE,
        modifier_flags: 0,
        unicode_char: Some(' '),
        timestamp_ms: 100,
        rtt_ms: 5,
        is_synthetic: false,
    });
    assert!(matches!(
        commit,
        MacImkDirective::InsertText { ref text, .. } if text == "việt "
    ));

    // Ctrl+Option+Esc triggers PanicReset
    let panic_reset = session.handle_key(&MacKeyEvent {
        key_code: KVK_ESCAPE,
        modifier_flags: NS_MOD_CONTROL | NS_MOD_OPTION,
        unicode_char: None,
        timestamp_ms: 120,
        rtt_ms: 2,
        is_synthetic: false,
    });
    assert!(matches!(
        panic_reset,
        MacImkDirective::UnmarkText {
            reason: ResetReason::PanicHotkey,
            ..
        }
    ));

    // Backspace when buffer empty passes through to OS
    let bs = session.handle_key(&MacKeyEvent {
        key_code: KVK_DELETE,
        modifier_flags: 0,
        unicode_char: None,
        timestamp_ms: 130,
        rtt_ms: 2,
        is_synthetic: false,
    });
    assert_eq!(bs, MacImkDirective::PassThrough);

    // Conflict auto-yields app profile
    let yielded = session.report_conflict(ConflictSignal::DuplicateChar);
    assert!(matches!(
        yielded,
        MacImkDirective::YieldToApp {
            reason: ResetReason::ConflictAutoYield,
            ..
        }
    ));
}

#[test]
fn host_carbon_secure_event_input_links_and_executes_cleanly() {
    // Verifies real macOS Carbon.framework `IsSecureEventInputEnabled` symbol resolution & execution.
    let _active: bool = is_secure_event_input_enabled();
}

#[test]
#[allow(unsafe_code)]
fn ffi_c_abi_roundtrip_and_null_pointer_safety() {
    // SAFETY: Testing explicit NULL-pointer guard behavior on all FFI entry points.
    unsafe {
        envi_mac_free(ptr::null_mut());
        envi_mac_free_string(ptr::null_mut());
        assert_eq!(
            envi_mac_focus_changed(ptr::null_mut(), ptr::null(), ptr::null()),
            0
        );
        let null_res = envi_mac_handle_key(ptr::null_mut(), 0, 0, 'a' as u32, 10, 1, 0);
        assert_eq!(null_res.kind, EnViMacActionKind::PassThrough);
    }

    let handle = envi_mac_new(0, 1); // Telex, Modern
    assert!(!handle.is_null());

    if let (Ok(bundle), Ok(cls)) = (
        CString::new("com.apple.TextEdit"),
        CString::new("NSTextView"),
    ) {
        // SAFETY: `handle` is live and both CStrings are valid NUL-terminated strings.
        let ep = unsafe { envi_mac_focus_changed(handle, bundle.as_ptr(), cls.as_ptr()) };
        assert_eq!(ep, 2);
    }

    // Type "hoaf" -> "hoà" via C-ABI (unless host currently has Secure Event Input enabled)
    if !is_secure_event_input_enabled() {
        let mut last_text = String::new();
        for (i, ch) in "hoaf".chars().enumerate() {
            // SAFETY: `handle` is live with exclusive single-thread test access.
            let res =
                unsafe { envi_mac_handle_key(handle, 0, 0, ch as u32, (i as u64 + 1) * 10, 3, 0) };
            assert_eq!(res.kind, EnViMacActionKind::SetMarkedText);
            assert!(!res.text_utf8.is_null());
            // SAFETY: `res.text_utf8` was returned non-null by `envi_mac_handle_key`.
            let s = unsafe { CStr::from_ptr(res.text_utf8) }
                .to_string_lossy()
                .into_owned();
            last_text = s;
            // SAFETY: `res.text_utf8` was allocated by `envi_mac_handle_key` and freed once here.
            unsafe { envi_mac_free_string(res.text_utf8) };
        }
        assert_eq!(last_text, "hoà");

        // SAFETY: `handle` is live; returned string is freed immediately.
        unsafe {
            let conflict = envi_mac_report_conflict(handle, 1);
            assert_eq!(conflict.kind, EnViMacActionKind::YieldToApp);
            envi_mac_free_string(conflict.text_utf8);
        }
    }

    // SAFETY: `handle` is live and freed exactly once here.
    unsafe { envi_mac_free(handle) };
}

/// Kiểm thử phủ kín toàn bộ 22 hàm C-ABI của `adapter-mac/src/ffi.rs` (cả giá trị hợp lệ lẫn con trỏ NULL).
#[test]
#[allow(unsafe_code)]
fn ffi_full_surface_coverage_and_null_guards() {
    use adapter_mac::ffi::*;
    // SAFETY: Kiểm thử an toàn con trỏ NULL cho toàn bộ điểm vào C-ABI.
    unsafe {
        envi_mac_set_legacy_mode(ptr::null_mut(), 1);
        envi_mac_set_smart_restore(ptr::null_mut(), 1);
        envi_mac_set_config(ptr::null_mut(), 1, 0);
        envi_mac_set_auto_capitalize(ptr::null_mut(), 1);
        envi_mac_set_quick_typing(ptr::null_mut(), 1);
        envi_mac_set_esc_restore_raw(ptr::null_mut(), 1);
        envi_mac_set_macros_only(ptr::null_mut(), 0);
        envi_mac_set_remote_policy(ptr::null_mut(), 1);
        envi_mac_set_auto_correct(ptr::null_mut(), 1);
        envi_mac_set_w_standalone_u_horn(ptr::null_mut(), 1);
        envi_mac_clear_macros(ptr::null_mut());
        envi_mac_recall_text(ptr::null_mut(), ptr::null());
        assert_eq!(
            envi_mac_add_macro(ptr::null_mut(), ptr::null(), ptr::null()),
            0
        );
        assert_eq!(envi_mac_is_key_slip(ptr::null_mut(), 0, 10, 1), 0);
        assert!(envi_mac_convert_charset(ptr::null(), 0).is_null());
        assert!(envi_mac_export_diagnostics_json(ptr::null_mut()).is_null());
        assert!(envi_mac_take_typing_report(ptr::null_mut()).is_null());
        assert_eq!(
            envi_mac_verify_update(
                ptr::null(),
                ptr::null(),
                0,
                ptr::null(),
                0,
                ptr::null(),
                ptr::null()
            ),
            0
        );
    }

    let h = envi_mac_new(1, 0); // VNI, Classic
    assert!(!h.is_null());
    // SAFETY: `h` hợp lệ, dùng đơn luồng, giải phóng đúng 1 lần ở cuối hàm.
    unsafe {
        envi_mac_set_config(h, 0, 1); // Telex, Modern
        envi_mac_set_legacy_mode(h, 1);
        envi_mac_set_smart_restore(h, 1);
        envi_mac_set_auto_capitalize(h, 1);
        envi_mac_set_quick_typing(h, 1);
        envi_mac_set_esc_restore_raw(h, 1);
        envi_mac_set_macros_only(h, 0);
        envi_mac_set_remote_policy(h, 0);
        envi_mac_set_auto_correct(h, 1);
        envi_mac_set_w_standalone_u_horn(h, 1);

        let k = CString::new("vn").unwrap_or_default();
        let v = CString::new("Việt Nam").unwrap_or_default();
        assert_eq!(envi_mac_add_macro(h, k.as_ptr(), v.as_ptr()), 1);
        envi_mac_clear_macros(h);

        // Chuyển mã qua FFI (bỏ dấu mode=4).
        let sample = CString::new("Tiếng Việt").unwrap_or_default();
        let conv = envi_mac_convert_charset(sample.as_ptr(), 4);
        assert!(!conv.is_null());
        assert_eq!(CStr::from_ptr(conv).to_string_lossy(), "Tieng Viet");
        envi_mac_free_string(conv);

        // Nhớ lại chữ trước con trỏ + kiểm tra chống giữ phím lỡ tay (`is_key_slip`).
        let before = CString::new("xin chao").unwrap_or_default();
        envi_mac_recall_text(h, before.as_ptr());
        assert_eq!(envi_mac_is_key_slip(h, 12, 100, 0), 0);
        assert_eq!(envi_mac_is_key_slip(h, 12, 200, 1), 1);
        assert_eq!(envi_mac_is_key_slip(h, 12, 1200, 1), 0);

        // Xuất chẩn đoán JSON và báo cáo gõ phím.
        let diag = envi_mac_export_diagnostics_json(h);
        assert!(!diag.is_null());
        envi_mac_free_string(diag);
        let rep = envi_mac_take_typing_report(h);
        if !rep.is_null() {
            envi_mac_free_string(rep);
        }

        // Các mã xung đột khác nhau.
        for code in 0..=4u8 {
            let r = envi_mac_report_conflict(h, code);
            envi_mac_free_string(r.text_utf8);
        }

        // Xác thực chữ ký cập nhật sai -> phải trả 0.
        let tag = CString::new("v1.0.39").unwrap_or_default();
        let asset = CString::new("EnVi-macos-arm64.dmg").unwrap_or_default();
        let sha = CString::new("0".repeat(64)).unwrap_or_default();
        let sums = b"bad sums";
        let sig = [0u8; 64];
        assert_eq!(
            envi_mac_verify_update(
                tag.as_ptr(),
                sums.as_ptr(),
                sums.len(),
                sig.as_ptr(),
                sig.len(),
                asset.as_ptr(),
                sha.as_ptr()
            ),
            0
        );

        envi_mac_free(h);
    }
}

/// Kiểm thử phủ sâu `imk_controller.rs` + `ffi.rs`: tất cả phím đặc biệt macOS (Return/KeypadEnter/Tab/Esc/Arrows),
/// chế độ LegacyInject + SafeCommit + UnmarkText/InsertText.
#[test]
#[allow(unsafe_code)]
fn mac_ffi_and_controller_exhaustive_keys_and_commit_modes() {
    use adapter_mac::ffi::*;
    let h = envi_mac_new(0, 1);
    assert!(!h.is_null());
    // SAFETY: `h` hợp lệ, dùng đơn luồng.
    unsafe {
        let bundle = CString::new("com.apple.TextEdit").unwrap_or_default();
        let cls = CString::new("NSTextView").unwrap_or_default();
        envi_mac_set_legacy_mode(h, 1);
        let _ = envi_mac_focus_changed(h, bundle.as_ptr(), cls.as_ptr());
        for (i, ch) in "vieetj ".chars().enumerate() {
            let kc = if ch == ' ' { 49 } else { 0 };
            let r = envi_mac_handle_key(h, kc, 0, ch as u32, (i as u64 + 1) * 15, 2, 0);
            envi_mac_free_string(r.text_utf8);
        }
        // Các mã phím vật lý macOS: Return(36), KeypadEnter(76), Tab(48), Delete(51), Esc(53), Arrows(123..=126), synthetic=1.
        for kc in [36u16, 76, 48, 51, 53, 123, 124, 125, 126] {
            let r = envi_mac_handle_key(h, kc, 0, 0, 200 + u64::from(kc), 2, 0);
            envi_mac_free_string(r.text_utf8);
        }
        let syn = envi_mac_handle_key(h, 0, 0, 'a' as u32, 400, 1, 1);
        assert_eq!(syn.kind, EnViMacActionKind::HandledNoOp);
        envi_mac_free_string(syn.text_utf8);

        // Chế độ Remote SafeCommit qua FFI.
        envi_mac_set_remote_policy(h, 1);
        let rem = CString::new("com.carriez.rustdesk").unwrap_or_default();
        let _ = envi_mac_focus_changed(h, rem.as_ptr(), cls.as_ptr());
        for (i, ch) in "chaof ".chars().enumerate() {
            let kc = if ch == ' ' { 49 } else { 0 };
            let r = envi_mac_handle_key(h, kc, 0, ch as u32, 500 + (i as u64) * 10, 2, 0);
            envi_mac_free_string(r.text_utf8);
        }
        envi_mac_free(h);
    }
}
