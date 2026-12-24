// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Comprehensive cross-platform regression suite covering EVERY historical bug in `docs/LESSONS.md`.
//! Runs on Ubuntu, macOS-15, and Windows CI runners on every push.

use core_ime::VietImeEngine;
use ime_protocol::{
    CommitMode, EpochToken, FocusContext, ImeAction, InputEvent, InputMethod, KeyCode,
    KeyModifiers, LayoutConfig, TonePlacement,
};

fn type_sequence(engine: &mut VietImeEngine, keys: &str, mode: CommitMode) -> String {
    let focus = FocusContext {
        focus_epoch: 1,
        app_id: "regression.test".to_owned(),
        class_name: "Editor".to_owned(),
        is_secure_input: false,
        is_remote_session: false,
        commit_mode: mode,
    };
    let mut out = String::new();
    for (seq, ch) in (1u64..).zip(keys.chars()) {
        let key = match ch {
            ' ' => KeyCode::Space,
            '\u{0008}' => KeyCode::Backspace,
            c => KeyCode::Char(c),
        };
        let ev = InputEvent {
            epoch: EpochToken::new(1, seq),
            timestamp_ms: seq * 10,
            rtt_ms: 1,
            scan_code: 0,
            virtual_key: 0,
            key,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        match engine.process_event(&focus, &ev) {
            ImeAction::CommitComposition { text, .. } | ImeAction::SafeCommitText { text, .. } => {
                out.push_str(&text);
            }
            ImeAction::PassThrough => {
                if ch == ' ' {
                    out.push(' ');
                } else if ch == '\u{0008}' {
                    let _ = out.pop();
                } else {
                    out.push(ch);
                }
            }
            _ => {}
        }
    }
    out.push_str(engine.current_rendered());
    out
}

#[test]
fn all_historical_vietnamese_and_english_lessons_never_regress() {
    let mut telex = VietImeEngine::new(LayoutConfig {
        method: InputMethod::Telex,
        tone_placement: TonePlacement::Modern,
        smart_restore: true,
        auto_correct: true,
        ..LayoutConfig::default()
    });

    // Every critical Vietnamese & English regression from docs/LESSONS.md
    let telex_cases = [
        ("nguyeenx ", "nguyễn "),
        ("hoawjc ", "hoặc "),
        ("dduwocj ", "được "),
        ("uwu ", "ưu "),
        ("luwu ", "lưu "),
        ("cuwus ", "cứu "),
        ("muwu ", "mưu "),
        ("quoocs ", "quốc "),
        ("gifn ", "gìn "),
        ("gieengs ", "giếng "),
        ("thuowr ", "thưở "),
        ("huow ", "hươ "),
        ("xooong ", "xoong "),
        ("sooocs ", "soóc "),
        ("mooocs ", "moóc "),
        ("huwfm ", "hừm "),
        ("trif ", "trì "),
        ("sex ", "sẽ "),
        ("sangs ", "sáng "),
        ("gieeux ", "giễu "),
        ("VIEETJ ", "VIỆT "),
        ("DDUWOCJ ", "ĐƯỢC "),
        ("ww ", "w "),
        ("https://a.vn ", "https://a.vn "),
        ("aws ", "aws "),
        ("raw ", "raw "),
        ("var ", "var "),
        ("for ", "for "),
        ("git ", "git "),
        ("ssh ", "ssh "),
        ("sql ", "sql "),
        ("host ", "host "),
        ("list ", "list "),
        ("post ", "post "),
        ("--release ", "--release "),
        ("$HOME ", "$HOME "),
    ];

    for (raw, expected) in telex_cases {
        telex.reset_word();
        let got = type_sequence(&mut telex, raw, CommitMode::Composition);
        assert_eq!(got, expected, "Telex regression on `{raw}`");
    }

    // VNI regression: consumed tone digits must not trigger code Smart Restore
    let mut vni = VietImeEngine::new(LayoutConfig {
        method: InputMethod::Vni,
        tone_placement: TonePlacement::Modern,
        smart_restore: true,
        auto_correct: true,
        ..LayoutConfig::default()
    });
    assert_eq!(
        type_sequence(&mut vni, "vie6t5 ", CommitMode::Composition),
        "việt "
    );
    vni.reset_word();
    assert_eq!(
        type_sequence(&mut vni, "http2 ", CommitMode::Composition),
        "http2 "
    );
}
