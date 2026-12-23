// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]

use core_ime::VietImeEngine;
use ime_protocol::{
    CommitMode, EpochToken, FocusContext, InputEvent, InputMethod, KeyCode, KeyModifiers,
    LayoutConfig, TonePlacement,
};

fn eval_word(eng: &mut VietImeEngine, raw: &str) -> String {
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let mut seq = 1u64;
    for ch in raw.chars() {
        let ev = InputEvent {
            epoch: EpochToken::new(1, seq),
            timestamp_ms: seq * 10,
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key: KeyCode::Char(ch),
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        let _ = eng.process_event(&focus, &ev);
        seq += 1;
    }
    let out = eng.current_rendered().to_owned();
    let _ = eng.process_event(
        &focus,
        &InputEvent {
            epoch: EpochToken::new(1, seq),
            timestamp_ms: seq * 10,
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key: KeyCode::Space,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        },
    );
    out
}

#[test]
fn expanded_vietnamese_golden_corpus_telex_and_vni() {
    let mut telex = VietImeEngine::new(LayoutConfig {
        method: InputMethod::Telex,
        tone_placement: TonePlacement::Modern,
        ..LayoutConfig::default()
    });

    let telex_cases = [
        ("vieetj", "việt"),
        ("tieengs", "tiếng"),
        ("dduwowngf", "đường"),
        ("nguwowif", "người"),
        ("truwowngf", "trường"),
        ("thuwowng", "thương"),
        ("thuoswng", "thướng"),
        ("nguoifw", "người"),
        ("nguyeenx", "nguyễn"),
        ("khuyeen", "khuyên"),
        ("chuyeenj", "chuyện"),
        ("quas", "quá"),
        ("quar", "quả"),
        ("quys", "quý"),
        ("quyf", "quỳ"),
        ("quyeenr", "quyển"),
        ("gias", "giá"),
        ("gif", "gì"),
        ("giuwax", "giữa"),
        ("giuwowngf", "giường"),
        ("hoaf", "hoà"),
        ("khoer", "khoẻ"),
        ("thuys", "thuý"),
        ("ngoaij", "ngoại"),
        ("khoeos", "khoéo"),
        ("khuyur", "khuỷu"),
        ("xuaan", "xuân"),
        ("hoangf", "hoàng"),
        ("nghieeng", "nghiêng"),
        ("nghiax", "nghĩa"),
        ("nhuwngx", "những"),
        ("nhieufe", "nhiều"),
        ("gawpj", "gặp"),
        ("lawms", "lắm"),
        ("gapwj", "gặp"),
        ("lamws", "lắm"),
        ("vafo", "vào"),
        ("vaof", "vào"),
        ("buoofi", "buồi"),
        ("cuoois", "cuối"),
        ("muoois", "muối"),
        ("duowis", "dưới"),
        ("tuowis", "tưới"),
        ("ruowuj", "rượu"),
        ("huowus", "hướu"),
        ("Dda", "Đa"),
        ("DDUWOWNGF", "ĐƯỜNG"),
        ("w", "ư"),
        ("ww", "w"),
        ("tw", "tư"),
        ("[", "ơ"),
        ("]", "ư"),
        ("coool", "cool"),
        ("seee", "see"),
        ("saww", "saw"),
        ("noww", "now"),
        ("aaa", "aa"),
        ("ddd", "dd"),
    ];
    for (input, expected) in telex_cases {
        assert_eq!(
            eval_word(&mut telex, input),
            expected,
            "Telex failed on `{input}`"
        );
    }

    let mut vni = VietImeEngine::new(LayoutConfig {
        method: InputMethod::Vni,
        tone_placement: TonePlacement::Modern,
        ..LayoutConfig::default()
    });
    let vni_cases = [
        ("vie6t5", "việt"),
        ("tie6ng1", "tiếng"),
        ("d9uo7ng2", "đường"),
        ("nguo7i2", "người"),
        ("nguye6n4", "nguyễn"),
        ("hoa2", "hoà"),
        ("khoe3", "khoẻ"),
        ("thuy1", "thuý"),
        ("qua1", "quá"),
        ("gia1", "giá"),
    ];
    for (input, expected) in vni_cases {
        assert_eq!(
            eval_word(&mut vni, input),
            expected,
            "VNI failed on `{input}`"
        );
    }
}

#[test]
fn expanded_english_and_code_smart_restore_corpus() {
    let mut eng = VietImeEngine::new(LayoutConfig::default());
    let code_tokens = [
        "struct",
        "free",
        "stream",
        "string",
        "class",
        "clone",
        "crate",
        "print",
        "println",
        "useState",
        "camelCase",
        "snake_case",
        "http2",
        "v2test",
        "https://npst6.github.io/EV",
        "npst66@gmail.com",
        "config.json",
        "src/lib.rs",
        "antigravity",
        "apple",
        "focus",
        "window",
        "override",
        "github",
        "rustdesk",
        "icon",
    ];
    for token in code_tokens {
        assert_eq!(
            eval_word(&mut eng, token),
            token,
            "Smart Restore should preserve `{token}`"
        );
    }
}
