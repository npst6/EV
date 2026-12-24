//! Viết hoa đầu câu (mặc định TẮT): sau `. ! ?` + cách, hoặc sau Enter.

use core_ime::VietImeEngine;
use ime_protocol::*;

fn typed(keys: &str, on: bool) -> String {
    let config = LayoutConfig {
        auto_capitalize: on,
        ..LayoutConfig::default()
    };
    let mut engine = VietImeEngine::new(config);
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut screen = String::new();
    for (seq, ch) in (1u64..).zip(keys.chars()) {
        let key = match ch {
            ' ' => KeyCode::Space,
            '<' => KeyCode::Backspace,
            '\n' => KeyCode::Enter,
            c => KeyCode::Char(c),
        };
        let event = InputEvent {
            epoch: EpochToken::new(1, seq),
            timestamp_ms: seq * 150,
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        match engine.process_event(&focus, &event) {
            ImeAction::PassThrough if ch == '<' => {
                screen.pop();
            }
            ImeAction::PassThrough => screen.push(ch),
            ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.push_str(&text);
                if ch == ' ' || ch == '\n' {
                    screen.push(ch);
                }
            }
            _ => {}
        }
    }
    screen
}

#[test]
fn capitalizes_only_the_start_of_a_new_sentence() {
    assert_eq!(
        typed("xong. ddi thooi! nhes? uwf\nvaang", true),
        "xong. Đi thôi! Nhé? Ừ\nVâng"
    );
    assert_eq!(typed("xong.  ddi", true), "xong.  Đi");
}

#[test]
fn leaves_the_rest_alone() {
    // Đầu đoạn chưa biết ngữ cảnh, dấu phẩy, tên miền, số: không viết hoa.
    assert_eq!(typed("anh, em", true), "anh, em");
    assert_eq!(typed("google.com nhes", true), "google.com nhé");
    assert_eq!(typed("so 1. 2 cai", true), "so 1. 2 cai");
    assert_eq!(typed("xong. <<<<<<ai", true), "ai");
}

#[test]
fn is_off_by_default() {
    assert!(!LayoutConfig::default().auto_capitalize);
    assert_eq!(typed("xong. ddi", false), "xong. đi");
}
