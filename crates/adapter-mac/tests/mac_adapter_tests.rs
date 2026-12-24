// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::ffi::{CStr, CString};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use adapter_mac::ffi::{
    vietime_mac_focus_changed, vietime_mac_free, vietime_mac_free_string, vietime_mac_handle_key,
    vietime_mac_new, vietime_mac_report_conflict, VietImeMacActionKind,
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
        vietime_mac_free(ptr::null_mut());
        vietime_mac_free_string(ptr::null_mut());
        assert_eq!(
            vietime_mac_focus_changed(ptr::null_mut(), ptr::null(), ptr::null()),
            0
        );
        let null_res = vietime_mac_handle_key(ptr::null_mut(), 0, 0, 'a' as u32, 10, 1, 0);
        assert_eq!(null_res.kind, VietImeMacActionKind::PassThrough);
    }

    let handle = vietime_mac_new(0, 1); // Telex, Modern
    assert!(!handle.is_null());

    if let (Ok(bundle), Ok(cls)) = (
        CString::new("com.apple.TextEdit"),
        CString::new("NSTextView"),
    ) {
        // SAFETY: `handle` is live and both CStrings are valid NUL-terminated strings.
        let ep = unsafe { vietime_mac_focus_changed(handle, bundle.as_ptr(), cls.as_ptr()) };
        assert_eq!(ep, 2);
    }

    // Type "hoaf" -> "hoà" via C-ABI (unless host currently has Secure Event Input enabled)
    if !is_secure_event_input_enabled() {
        let mut last_text = String::new();
        for (i, ch) in "hoaf".chars().enumerate() {
            // SAFETY: `handle` is live with exclusive single-thread test access.
            let res = unsafe {
                vietime_mac_handle_key(handle, 0, 0, ch as u32, (i as u64 + 1) * 10, 3, 0)
            };
            assert_eq!(res.kind, VietImeMacActionKind::SetMarkedText);
            assert!(!res.text_utf8.is_null());
            // SAFETY: `res.text_utf8` was returned non-null by `vietime_mac_handle_key`.
            let s = unsafe { CStr::from_ptr(res.text_utf8) }
                .to_string_lossy()
                .into_owned();
            last_text = s;
            // SAFETY: `res.text_utf8` was allocated by `vietime_mac_handle_key` and freed once here.
            unsafe { vietime_mac_free_string(res.text_utf8) };
        }
        assert_eq!(last_text, "hoà");

        // SAFETY: `handle` is live; returned string is freed immediately.
        unsafe {
            let conflict = vietime_mac_report_conflict(handle, 1);
            assert_eq!(conflict.kind, VietImeMacActionKind::YieldToApp);
            vietime_mac_free_string(conflict.text_utf8);
        }
    }

    // SAFETY: `handle` is live and freed exactly once here.
    unsafe { vietime_mac_free(handle) };
}
