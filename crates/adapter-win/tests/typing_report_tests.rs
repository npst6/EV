// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! "Lưu đoạn vừa gõ" phải phát lại được lỗi, và không bao giờ giữ chữ trong ô mật khẩu.

#![forbid(unsafe_code)]

use adapter_win::{WinFocusInfo, WinKeyEvent, WinSession};
use ime_protocol::{KeyModifiers, LayoutConfig};

fn session(class: &str) -> WinSession {
    let mut session = WinSession::new(LayoutConfig::default());
    let _ = session.on_focus_changed(&WinFocusInfo {
        hwnd: 1,
        process_name: "thu.exe".to_owned(),
        class_name: class.to_owned(),
        tsf_available: false,
    });
    session
}

fn type_keys(session: &mut WinSession, keys: &str) {
    for (i, ch) in keys.chars().enumerate() {
        let _ = session.handle_key(&WinKeyEvent {
            scan_code: 0,
            virtual_key: 0,
            unicode_char: Some(ch),
            modifiers: KeyModifiers::default(),
            timestamp_ms: (i as u64 + 1) * 100,
            rtt_ms: 2,
            is_synthetic: false,
        });
    }
}

#[test]
fn report_has_the_keys_and_the_resulting_text_then_forgets() {
    let mut s = session("RichEdit");
    type_keys(&mut s, "thuwr");
    let report = s.take_typing_report();
    assert!(report.contains("thuwr"), "{report}");
    assert!(report.contains("thử"), "{report}");
    assert_eq!(s.take_typing_report(), "", "lấy rồi thì phải quên");
}

#[test]
fn clearing_leaves_nothing_behind() {
    let mut s = session("RichEdit");
    type_keys(&mut s, "bimat");
    s.clear_typing_log();
    assert_eq!(s.take_typing_report(), "");
}
