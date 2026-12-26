// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]

use adapter_linux::{
    LinuxDirective, LinuxDisplayServer, LinuxImeFrontend, LinuxKeyEvent, LinuxSession,
    XKB_KEY_SPACE,
};
use ime_protocol::{KeyModifiers, LayoutConfig};

#[test]
fn linux_ibus_wayland_composes_and_respects_password_purpose() {
    let mut session = LinuxSession::new(
        LayoutConfig::default(),
        LinuxImeFrontend::IBus,
        LinuxDisplayServer::Wayland,
    );
    let _ = session.on_focus_in("org.gnome.TextEditor", false, false);

    let mut last = LinuxDirective::ForwardKeyEvent;
    for (i, ch) in "dduwowngf".chars().enumerate() {
        last = session.process_key(&LinuxKeyEvent {
            keysym: ch as u32,
            keycode: 0,
            unicode_char: Some(ch),
            modifiers: KeyModifiers::default(),
            is_release: false,
            timestamp_ms: (i as u64 + 1) * 10,
            rtt_ms: 3,
        });
    }
    assert!(matches!(
        last,
        LinuxDirective::UpdatePreedit { ref text, visible: true, .. } if text == "đường"
    ));

    // Key-release is always forwarded
    let rel = session.process_key(&LinuxKeyEvent {
        keysym: 'f' as u32,
        keycode: 0,
        unicode_char: Some('f'),
        modifiers: KeyModifiers::default(),
        is_release: true,
        timestamp_ms: 100,
        rtt_ms: 1,
    });
    assert_eq!(rel, LinuxDirective::ForwardKeyEvent);

    // Space commits cleanly
    let commit = session.process_key(&LinuxKeyEvent {
        keysym: XKB_KEY_SPACE,
        keycode: 65,
        unicode_char: Some(' '),
        modifiers: KeyModifiers::default(),
        is_release: false,
        timestamp_ms: 110,
        rtt_ms: 3,
    });
    assert!(matches!(
        commit,
        LinuxDirective::CommitText { ref text, .. } if text == "đường "
    ));

    // Password input purpose -> PassThrough
    let _ = session.on_focus_in("org.mozilla.firefox", true, false);
    let pw = session.process_key(&LinuxKeyEvent {
        keysym: 'a' as u32,
        keycode: 38,
        unicode_char: Some('a'),
        modifiers: KeyModifiers::default(),
        is_release: false,
        timestamp_ms: 120,
        rtt_ms: 2,
    });
    assert_eq!(pw, LinuxDirective::ForwardKeyEvent);

    // Remote Desktop client (RustDesk / Remmina / Chrome Remote Desktop) -> auto PassThrough (anti-conflict)
    for remote_app in [
        "rustdesk",
        "org.remmina.Remmina",
        "xfreerdp",
        "chrome-remotedesktop",
    ] {
        let _ = session.on_focus_in(remote_app, false, false);
        let r = session.process_key(&LinuxKeyEvent {
            keysym: 'a' as u32,
            keycode: 38,
            unicode_char: Some('a'),
            modifiers: KeyModifiers::default(),
            is_release: false,
            timestamp_ms: 130,
            rtt_ms: 2,
        });
        assert_eq!(
            r,
            LinuxDirective::ForwardKeyEvent,
            "Linux remote client `{remote_app}` must auto-yield to prevent 2-IME conflict"
        );
    }
}

/// Kiểm thử hồi quy: mở từ cũ đứng trước con trỏ để sửa dấu trên Linux, và bỏ qua ở ô mật khẩu.
#[test]
fn linux_recall_word_edits_middle_and_skips_passwords() {
    let mut session = LinuxSession::new(
        LayoutConfig::default(),
        LinuxImeFrontend::IBus,
        LinuxDisplayServer::Wayland,
    );
    let _ = session.on_focus_in("org.gnome.TextEditor", false, false);
    assert!(session.recall_word("chao"));
    let toned = session.process_key(&LinuxKeyEvent {
        keysym: 'f' as u32,
        keycode: 0,
        unicode_char: Some('f'),
        modifiers: KeyModifiers::default(),
        is_release: false,
        timestamp_ms: 10,
        rtt_ms: 1,
    });
    assert!(matches!(
        toned,
        LinuxDirective::UpdatePreedit { ref text, .. } if text == "chào"
    ));

    // Ô mật khẩu: tuyệt đối không mở từ cũ.
    let _ = session.on_focus_in("org.mozilla.firefox", true, false);
    assert!(!session.recall_word("secret"));
}

/// Kiểm thử phủ sâu `adapter-linux/src/lib.rs`: mọi phím XKB (Enter/KP_Enter/Tab/Escape/BackSpace/Arrows),
/// `on_focus_out`, `report_conflict`, `SafeCommit` trên remote, và getters.
#[test]
fn linux_session_exhaustive_xkb_keys_conflict_and_safe_commit() {
    use ime_protocol::{ConflictSignal, RemoteCommitPolicy};
    let mut session = LinuxSession::new(
        LayoutConfig {
            remote_policy: RemoteCommitPolicy::LocalSafeCommit,
            ..LayoutConfig::default()
        },
        LinuxImeFrontend::IBus,
        LinuxDisplayServer::Wayland,
    );
    assert_eq!(session.frontend(), LinuxImeFrontend::IBus);
    assert_eq!(session.display_server(), LinuxDisplayServer::Wayland);
    let _ = session.on_focus_in("gedit", false, false);
    let _ = session.process_key(&LinuxKeyEvent {
        keysym: 'a' as u32,
        keycode: 38,
        unicode_char: Some('a'),
        modifiers: KeyModifiers::default(),
        is_release: false,
        timestamp_ms: 10,
        rtt_ms: 1,
    });
    assert_eq!(session.on_focus_out().as_deref(), Some("a"));
    assert_eq!(session.on_focus_out(), None);

    // Các phím XKB đặc biệt: Return, KP_Enter, Tab, Escape, BackSpace, Arrows/Home/End/PgUp/PgDn.
    let _ = session.on_focus_in("gedit", false, false);
    for ks in [
        0xff0du32, 0xff8d, 0xff09, 0xff1b, 0xff08, 0xff50, 0xff51, 0xff52, 0xff53, 0xff54, 0xff55,
        0xff56, 0xff57,
    ] {
        let _ = session.process_key(&LinuxKeyEvent {
            keysym: ks,
            keycode: 0,
            unicode_char: None,
            modifiers: KeyModifiers::default(),
            is_release: false,
            timestamp_ms: 100 + u64::from(ks & 0xff),
            rtt_ms: 1,
        });
    }
    let _ = session.report_conflict(ConflictSignal::EpochDrift);

    // Remote SafeCommit
    let _ = session.on_focus_in("rustdesk", false, true);
    let _ = session.process_key(&LinuxKeyEvent {
        keysym: 'c' as u32,
        keycode: 0,
        unicode_char: Some('c'),
        modifiers: KeyModifiers::default(),
        is_release: false,
        timestamp_ms: 200,
        rtt_ms: 2,
    });
    let sp = session.process_key(&LinuxKeyEvent {
        keysym: XKB_KEY_SPACE,
        keycode: 65,
        unicode_char: Some(' '),
        modifiers: KeyModifiers::default(),
        is_release: false,
        timestamp_ms: 210,
        rtt_ms: 2,
    });
    assert!(matches!(sp, LinuxDirective::CommitText { ref text, .. } if text == "c "));
}

/// Hồi quy 26/12/2026 (gõ thật qua IBus): gõ `toan `, xóa lùi dấu cách rồi bấm `s` thì mất cả chữ
/// `toan`. Ứng dụng gọi `reset` sau Backspace nên kỷ nguyên tiêu điểm đổi; bộ lõi chỉ nhận ra ở phím
/// kế tiếp và xóa luôn từ vừa mở lại, trong khi chữ trên màn hình đã bị xóa.
#[test]
fn linux_recall_right_after_reset_keeps_the_word() {
    let mut session = LinuxSession::new(
        LayoutConfig::default(),
        LinuxImeFrontend::IBus,
        LinuxDisplayServer::Wayland,
    );
    let key = |ch: char, ts: u64| LinuxKeyEvent {
        keysym: u32::from(ch),
        keycode: 0,
        unicode_char: Some(ch),
        modifiers: KeyModifiers::default(),
        is_release: false,
        timestamp_ms: ts,
        rtt_ms: 1,
    };
    let _ = session.on_focus_in("org.gnome.TextEditor", false, false);
    let _ = session.process_key(&key('a', 10));
    let _ = session.on_focus_out();
    assert!(session.recall_word("toan"));
    let toned = session.process_key(&key('s', 20));
    assert!(
        matches!(toned, LinuxDirective::UpdatePreedit { ref text, .. } if text == "toán"),
        "{toned:?}"
    );
}
