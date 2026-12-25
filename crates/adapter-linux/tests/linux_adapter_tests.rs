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
