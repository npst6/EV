// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Focus nhảy sang ô mật khẩu trong cùng cửa sổ (Tab, click) phải được nhận ra ở phím kế tiếp.

#![forbid(unsafe_code)]

use adapter_win::{
    WinDirective, WinElevationState, WinFocusInfo, WinKeyEvent, WinOsProbe, WinSession,
};
use ime_protocol::{KeyModifiers, LayoutConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Default)]
struct Probe(Arc<AtomicBool>);

impl WinOsProbe for Probe {
    fn elevation_state(&self, _hwnd: u64) -> WinElevationState {
        WinElevationState::SameIntegrity
    }
    fn clipboard_sequence_number(&self) -> u32 {
        0
    }
    fn is_password_control(&self, _hwnd: u64, _class: &str) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

fn key(vk: u16, ch: char, ts: u64) -> WinKeyEvent {
    WinKeyEvent {
        scan_code: 0,
        virtual_key: vk,
        unicode_char: Some(ch),
        modifiers: KeyModifiers::default(),
        timestamp_ms: ts,
        rtt_ms: 2,
        is_synthetic: false,
    }
}

fn typed_after_focus_moves(move_focus: impl FnOnce(&mut WinSession<Probe>)) -> [WinDirective; 2] {
    let password = Arc::new(AtomicBool::new(false));
    let mut s = WinSession::with_probe(LayoutConfig::default(), Probe(password.clone()));
    s.on_focus_changed(&WinFocusInfo {
        hwnd: 1,
        process_name: "app.exe".to_owned(),
        class_name: "Edit".to_owned(),
        tsf_available: false,
    });
    // Lúc phím Tab / click tới nơi, focus vẫn còn ở ô cũ.
    move_focus(&mut s);
    password.store(true, Ordering::SeqCst);
    [
        s.handle_key(&key(0x41, 'a', 300)),
        s.handle_key(&key(0x41, 'a', 450)),
    ]
}

fn assert_untouched(out: &[WinDirective; 2]) {
    assert!(
        out.iter().all(|d| matches!(d, WinDirective::PassThrough)),
        "mật khẩu bị biến đổi: {out:?}"
    );
}

#[test]
fn tab_into_password_field_is_detected() {
    assert_untouched(&typed_after_focus_moves(|s| {
        let _ = s.handle_key(&key(0x09, '\t', 100));
    }));
}

#[test]
fn click_into_password_field_is_detected() {
    assert_untouched(&typed_after_focus_moves(WinSession::reset_word));
}
