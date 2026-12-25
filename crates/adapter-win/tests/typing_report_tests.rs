// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! "Lưu đoạn vừa gõ" phải phát lại được lỗi, và không bao giờ giữ chữ trong ô mật khẩu.

#![forbid(unsafe_code)]

use adapter_win::{WinElevationState, WinFocusInfo, WinKeyEvent, WinOsProbe, WinSession};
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

fn type_keys<P: WinOsProbe>(session: &mut WinSession<P>, keys: &str) {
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

#[derive(Debug)]
struct PasswordBox;

impl WinOsProbe for PasswordBox {
    fn elevation_state(&self, _hwnd: u64) -> WinElevationState {
        WinElevationState::SameIntegrity
    }
    fn clipboard_sequence_number(&self) -> u32 {
        0
    }
    fn is_password_control(&self, _hwnd: u64, class: &str) -> bool {
        class == "MatKhau"
    }
}

#[test]
fn password_fields_are_never_kept_and_erase_what_came_before() {
    let mut s = WinSession::with_probe(LayoutConfig::default(), PasswordBox);
    let go = |s: &mut WinSession<PasswordBox>, class: &str| {
        let _ = s.on_focus_changed(&WinFocusInfo {
            hwnd: 1,
            process_name: "thu.exe".to_owned(),
            class_name: class.to_owned(),
            tsf_available: false,
        });
    };
    go(&mut s, "Edit");
    type_keys(&mut s, "truoc");
    go(&mut s, "MatKhau");
    type_keys(&mut s, "bimat");
    assert_eq!(s.take_typing_report(), "");
    go(&mut s, "Edit");
    type_keys(&mut s, "sau");
    let report = s.take_typing_report();
    assert!(report.contains("sau"), "{report}");
    assert!(
        !report.contains("bimat") && !report.contains("truoc"),
        "{report}"
    );
}
