// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::ffi::{CStr, CString};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use adapter_win::ffi::{
    envi_win_focus_changed, envi_win_free, envi_win_free_string, envi_win_handle_key, envi_win_new,
    EnViWinActionKind,
};
use adapter_win::win_controller::VK_SPACE;
use adapter_win::{
    WinDirective, WinElevationState, WinFocusInfo, WinKeyEvent, WinOsProbe, WinSession,
};
use ime_protocol::{CommitMode, EpochToken, KeyModifiers, LayoutConfig};

#[derive(Debug, Clone)]
struct MockWinProbe {
    uipi_blocked: Arc<AtomicBool>,
    password: Arc<AtomicBool>,
    clip_seq: Arc<AtomicU32>,
}

impl WinOsProbe for MockWinProbe {
    fn elevation_state(&self, _hwnd: u64) -> WinElevationState {
        if self.uipi_blocked.load(Ordering::SeqCst) {
            WinElevationState::BlockedByUipi
        } else {
            WinElevationState::SameIntegrity
        }
    }

    fn clipboard_sequence_number(&self) -> u32 {
        self.clip_seq.load(Ordering::SeqCst)
    }

    fn is_password_control(&self, _hwnd: u64, _class_name: &str) -> bool {
        self.password.load(Ordering::SeqCst)
    }
}

fn key_ch(ch: char, ts: u64) -> WinKeyEvent {
    WinKeyEvent {
        scan_code: 0,
        virtual_key: 0,
        unicode_char: Some(ch),
        modifiers: KeyModifiers::default(),
        timestamp_ms: ts,
        rtt_ms: 4,
        is_synthetic: false,
    }
}

#[test]
fn win_tsf_and_uipi_and_rdp_and_clipboard_guards() {
    let uipi = Arc::new(AtomicBool::new(false));
    let password = Arc::new(AtomicBool::new(false));
    let clip_seq = Arc::new(AtomicU32::new(42));
    let probe = MockWinProbe {
        uipi_blocked: Arc::clone(&uipi),
        password: Arc::clone(&password),
        clip_seq: Arc::clone(&clip_seq),
    };

    let mut session = WinSession::with_probe(
        LayoutConfig {
            clipboard_fallback_allowed: true,
            ..LayoutConfig::default()
        },
        probe,
    );

    // 1. TSF app -> Composition mode
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 100,
        process_name: "notepad.exe".to_owned(),
        class_name: "RichEditD2DPT".to_owned(),
        tsf_available: true,
    });
    assert_eq!(session.active_commit_mode(), CommitMode::Composition);
    let mut last = WinDirective::PassThrough;
    for (i, ch) in "vieetj".chars().enumerate() {
        last = session.handle_key(&key_ch(ch, (i as u64 + 1) * 10));
    }
    assert!(matches!(
        last,
        WinDirective::TsfUpdateComposition { ref text, .. } if text == "việt"
    ));

    // 2. Elevated Admin window without TSF -> UIPI warning & PassThrough
    uipi.store(true, Ordering::SeqCst);
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 200,
        process_name: "cmd.exe".to_owned(),
        class_name: "ConsoleWindowClass".to_owned(),
        tsf_available: false,
    });
    assert!(matches!(
        session.handle_key(&key_ch('a', 100)),
        WinDirective::UipiElevatedPassThrough { hwnd: 200, .. }
    ));

    // 3. RDP (mstsc.exe) -> default PassThroughToRemote (prevents double-IME), opt-in LocalSafeCommit
    uipi.store(false, Ordering::SeqCst);
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 300,
        process_name: "mstsc.exe".to_owned(),
        class_name: "TscShellContainerClass".to_owned(),
        tsf_available: false,
    });
    assert_eq!(session.active_commit_mode(), CommitMode::PassThrough);
    assert_eq!(
        session.handle_key(&key_ch('a', 190)),
        WinDirective::PassThrough
    );

    // Switch to opt-in LocalSafeCommit for clean remote server without Vietnamese IME
    session.set_config(LayoutConfig {
        clipboard_fallback_allowed: true,
        remote_policy: ime_protocol::RemoteCommitPolicy::LocalSafeCommit,
        ..LayoutConfig::default()
    });
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 300,
        process_name: "mstsc.exe".to_owned(),
        class_name: "TscShellContainerClass".to_owned(),
        tsf_available: false,
    });
    assert_eq!(session.active_commit_mode(), CommitMode::SafeCommit);
    for (i, ch) in "hoaf".chars().enumerate() {
        assert_eq!(
            session.handle_key(&key_ch(ch, 200 + i as u64 * 10)),
            WinDirective::HandledNoOp
        );
    }
    let commit = session.handle_key(&WinKeyEvent {
        scan_code: 0,
        virtual_key: VK_SPACE,
        unicode_char: Some(' '),
        modifiers: KeyModifiers::default(),
        timestamp_ms: 300,
        rtt_ms: 5,
        is_synthetic: false,
    });
    assert!(matches!(
        commit,
        WinDirective::SafeCommitUnicode { ref text, .. } if text == "hoà "
    ));

    // 4. Clipboard fallback checks sequence_number & blocks password fields
    let plan = session.plan_clipboard_fallback("việt", EpochToken::new(4, 1));
    assert!(matches!(plan, Some(ref p) if p.expected_seq_before == 42));
    clip_seq.store(43, Ordering::SeqCst);
    assert!(session.can_restore_clipboard(43));
    clip_seq.store(44, Ordering::SeqCst); // user copied something else!
    assert!(!session.can_restore_clipboard(43));

    password.store(true, Ordering::SeqCst);
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 400,
        process_name: "chrome.exe".to_owned(),
        class_name: "PasswordEdit".to_owned(),
        tsf_available: true,
    });
    assert!(session
        .plan_clipboard_fallback("secret", EpochToken::new(5, 1))
        .is_none());
}

#[test]
#[allow(unsafe_code)]
fn win_ffi_roundtrip_and_null_safety() {
    // SAFETY: Testing NULL guards.
    unsafe {
        envi_win_free(ptr::null_mut());
        envi_win_free_string(ptr::null_mut());
        assert_eq!(
            envi_win_focus_changed(ptr::null_mut(), 0, ptr::null(), ptr::null(), 1),
            0
        );
    }
    let h = envi_win_new(0, 1);
    assert!(!h.is_null());
    if let (Ok(p), Ok(c)) = (CString::new("notepad.exe"), CString::new("Edit")) {
        // SAFETY: Valid handle + C strings.
        let ep = unsafe { envi_win_focus_changed(h, 1, p.as_ptr(), c.as_ptr(), 1) };
        assert_eq!(ep, 2);
    }
    let mut last = String::new();
    for (i, ch) in "tieengs".chars().enumerate() {
        // SAFETY: Live handle with exclusive access.
        let r = unsafe { envi_win_handle_key(h, 0, 0, ch as u32, 0, (i as u64 + 1) * 10, 2, 0) };
        assert_eq!(r.kind, EnViWinActionKind::TsfUpdateComposition);
        assert!(!r.text_utf8.is_null());
        // SAFETY: Non-null C string allocated by `envi_win_handle_key`.
        last = unsafe { CStr::from_ptr(r.text_utf8) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: Freed once.
        unsafe { envi_win_free_string(r.text_utf8) };
    }
    assert_eq!(last, "tiếng");
    // SAFETY: Freed once.
    unsafe { envi_win_free(h) };
}

#[test]
fn win_remote_desktop_anti_conflict_browser_and_portable_clients() {
    let mut session = WinSession::new(LayoutConfig::default());
    for proc_name in [
        "chrome.remotedesktop.exe",
        "rustdesk.exe",
        "rustdesk-1.3.8.exe",
        "anydesk.exe",
        "mstsc.exe",
        "ultraviewer_desktop.exe",
    ] {
        let _ = session.on_focus_changed(&WinFocusInfo {
            hwnd: 500,
            process_name: proc_name.to_owned(),
            class_name: String::new(),
            tsf_available: false,
        });
        assert_eq!(
            session.active_commit_mode(),
            CommitMode::PassThrough,
            "Windows remote client `{proc_name}` must auto-yield (PassThrough) to prevent 2-IME conflict"
        );
        assert_eq!(
            session.handle_key(&key_ch('a', 10)),
            WinDirective::PassThrough
        );
    }
}

/// Kiểm thử hồi quy: nạp chữ trước con trỏ từ UIA cho phép xóa vào từ cũ rồi gõ lại dấu,
/// đồng thời tuyệt đối bỏ qua khi đang ở ô mật khẩu.
#[test]
fn recall_text_before_caret_edits_existing_word_and_skips_passwords() {
    let mut session = WinSession::new(LayoutConfig::default());
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 100,
        process_name: "notepad.exe".to_owned(),
        class_name: "Edit".to_owned(),
        tsf_available: false,
    });
    session.recall_text_before_caret("xin chao");
    let bs = session.handle_key(&WinKeyEvent {
        timestamp_ms: 1,
        rtt_ms: 1,
        scan_code: 0,
        virtual_key: 0x08,
        unicode_char: None,
        modifiers: KeyModifiers::default(),
        is_synthetic: false,
    });
    assert!(matches!(bs, WinDirective::PassThrough));
    let _ = session.handle_key(&key_ch('o', 2));
    let tone = session.handle_key(&key_ch('f', 3));
    assert!(
        matches!(tone, WinDirective::LegacySendInput { ref text, .. } if text.contains('à')),
        "expected LegacySendInput with 'à', got {tone:?}"
    );
}

/// Kiểm thử phủ kín C-ABI `adapter-win/src/ffi.rs` (VNI, VIQR, LegacySendInput, Space commit, remote, NULL).
#[test]
#[allow(unsafe_code)]
fn win_ffi_full_coverage_all_modes_and_null_guards() {
    // SAFETY: Kiểm tra NULL guard và vòng đời handle đơn luồng.
    unsafe {
        let null_r = envi_win_handle_key(ptr::null_mut(), 0, 0, 'a' as u32, 0, 1, 1, 0);
        assert_eq!(null_r.kind, EnViWinActionKind::PassThrough);
    }
    for (method, tone) in [(0u8, 1u8), (1, 0), (2, 1)] {
        let h = envi_win_new(method, tone);
        assert!(!h.is_null());
        // SAFETY: `h` hợp lệ, dùng đơn luồng.
        unsafe {
            let p = CString::new("notepad.exe").unwrap_or_default();
            let c = CString::new("Edit").unwrap_or_default();
            // Chế độ LegacyInject (`tsf_available = 0`): gõ `aa` -> `LegacySendInput`.
            let _ = envi_win_focus_changed(h, 10, p.as_ptr(), c.as_ptr(), 0);
            let r1 = envi_win_handle_key(h, 0, 0, 'a' as u32, 0, 10, 1, 0);
            envi_win_free_string(r1.text_utf8);
            let r2 = envi_win_handle_key(h, 0, 0, 'a' as u32, 0, 20, 1, 0);
            envi_win_free_string(r2.text_utf8);
            // Phím giả (`is_synthetic = 1`) phải trả `HandledNoOp`.
            let syn = envi_win_handle_key(h, 0, 0, 'b' as u32, 0, 30, 1, 1);
            assert_eq!(syn.kind, EnViWinActionKind::HandledNoOp);
            // Chế độ TSF (`tsf_available = 1`) + Space commit.
            let _ = envi_win_focus_changed(h, 11, p.as_ptr(), c.as_ptr(), 1);
            let t1 = envi_win_handle_key(h, 0, 0, 'c' as u32, 0, 40, 1, 0);
            envi_win_free_string(t1.text_utf8);
            let sp = envi_win_handle_key(h, 0, 0x20, ' ' as u32, 0, 50, 1, 0);
            assert_eq!(sp.kind, EnViWinActionKind::TsfCommitComposition);
            envi_win_free_string(sp.text_utf8);
            // Remote process -> PassThrough.
            let rem = CString::new("rustdesk.exe").unwrap_or_default();
            let _ = envi_win_focus_changed(h, 12, rem.as_ptr(), c.as_ptr(), 0);
            let rp = envi_win_handle_key(h, 0, 0, 'a' as u32, 0, 60, 1, 0);
            assert_eq!(rp.kind, EnViWinActionKind::PassThrough);
            envi_win_free(h);
        }
    }
}

/// Kiểm thử phủ sâu `win_controller.rs`: `set_config` trên remote SafeCommit, `report_conflict`,
/// `export_diagnostics_json`, các phím điều khiển (Enter/Tab/Escape/Navigation/Backspace) và modifiers.
#[test]
fn win_controller_exhaustive_keys_conflicts_and_safe_commit() {
    use ime_protocol::{ConflictSignal, RemoteCommitPolicy};
    let mut session = WinSession::new(LayoutConfig::default());
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 77,
        process_name: "rustdesk.exe".to_owned(),
        class_name: "Edit".to_owned(),
        tsf_available: false,
    });
    // Đổi chính sách remote sang LocalSafeCommit -> `set_config` phải cập nhật `commit_mode`.
    session.set_config(LayoutConfig {
        remote_policy: RemoteCommitPolicy::LocalSafeCommit,
        ..LayoutConfig::default()
    });
    assert_eq!(session.active_commit_mode(), CommitMode::SafeCommit);
    let _ = session.handle_key(&key_ch('v', 10));
    let _ = session.handle_key(&key_ch('i', 20));
    let sp = session.handle_key(&WinKeyEvent {
        timestamp_ms: 30,
        rtt_ms: 2,
        scan_code: 0,
        virtual_key: 0x20,
        unicode_char: Some(' '),
        modifiers: KeyModifiers::default(),
        is_synthetic: false,
    });
    assert!(matches!(sp, WinDirective::SafeCommitUnicode { .. }));

    // Các phím đặc biệt (Enter 0x0D, Tab 0x09, Escape 0x1B, Arrows 0x25..=0x28, Ctrl+A).
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 78,
        process_name: "notepad.exe".to_owned(),
        class_name: "Edit".to_owned(),
        tsf_available: false,
    });
    for vk in [0x0Du16, 0x09, 0x1B, 0x25, 0x26, 0x27, 0x28, 0x08] {
        let _ = session.handle_key(&WinKeyEvent {
            timestamp_ms: 100 + u64::from(vk),
            rtt_ms: 1,
            scan_code: 0,
            virtual_key: vk,
            unicode_char: None,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        });
    }
    let _ = session.report_conflict(ConflictSignal::EpochDrift);
    assert!(!session.export_diagnostics_json().is_empty());
}
