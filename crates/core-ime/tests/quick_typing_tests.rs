//! Gõ nhanh và "chỉ gõ tắt" (khi đang ở tiếng Anh). Cả hai mặc định TẮT.

use core_ime::VietImeEngine;
use ime_protocol::*;

fn run(config: LayoutConfig, keys: &str) -> String {
    drive(VietImeEngine::new(config), keys)
}

fn drive(mut engine: VietImeEngine, keys: &str) -> String {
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
            }
            _ => {}
        }
    }
    screen
}

fn quick(keys: &str) -> String {
    let config = LayoutConfig {
        quick_typing: true,
        ..LayoutConfig::default()
    };
    run(config, keys)
}

fn macros_only(keys: &str) -> String {
    let config = LayoutConfig {
        macros_only: true,
        ..LayoutConfig::default()
    };
    let mut engine = VietImeEngine::new(config);
    assert!(engine
        .dictionary_mut()
        .insert("vn".into(), "Việt Nam".into())
        .is_ok());
    drive(engine, keys)
}

#[test]
fn doubled_onsets_and_short_consonants_expand() {
    assert_eq!(quick("ccaof kkoong nna "), "chào không nga ");
    assert_eq!(quick("fair jaf "), "phải già ");
    assert_eq!(quick("Fair "), "Phải ");
    assert_eq!(quick("mag thah tisk "), "mang thanh tích ");
}

#[test]
fn quick_typing_leaves_ordinary_words_alone() {
    // Phụ âm cuối chỉ đổi khi ra âm tiết Việt thật; chữ đôi giữa từ giữ nguyên.
    assert_eq!(quick("blog book happy "), "blog book happy ");
    assert_eq!(run(LayoutConfig::default(), "cào fair "), "cào fair ");
}

#[test]
fn macros_only_mode_types_literally_but_still_expands() {
    assert_eq!(
        macros_only("vn tieengs vieetj, vn<<n "),
        "Việt Nam tieengs vieetj, n "
    );
}
