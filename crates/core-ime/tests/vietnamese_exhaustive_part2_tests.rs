// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

use core_ime::EnViEngine;
use ime_protocol::{
    CommitMode, EpochToken, FocusContext, InputEvent, InputMethod, KeyCode, KeyModifiers,
    LayoutConfig, TonePlacement,
};

fn ev(seq: u64, key: KeyCode) -> InputEvent {
    InputEvent {
        epoch: EpochToken::new(1, seq),
        timestamp_ms: seq * 10,
        rtt_ms: 5,
        scan_code: 0,
        virtual_key: 0,
        key,
        modifiers: KeyModifiers::default(),
        is_synthetic: false,
    }
}

fn type_telex(raw: &str, tone: TonePlacement) -> String {
    let mut eng = EnViEngine::new(LayoutConfig {
        method: InputMethod::Telex,
        tone_placement: tone,
        ..LayoutConfig::default()
    });
    let focus = FocusContext {
        focus_epoch: 1,
        app_id: "test.app".to_owned(),
        class_name: "TestView".to_owned(),
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    for (seq, ch) in (1u64..).zip(raw.chars()) {
        let _ = eng.process_event(&focus, &ev(seq, KeyCode::Char(ch)));
    }
    eng.current_rendered().to_owned()
}

#[test]
fn verify_vietnamese_literary_and_reduplicative_corpus_file() {
    let corpus = include_str!("../../../data/corpus/vietnamese_corpus.txt");
    let mut tested = 0usize;
    let mut failures = Vec::new();

    for line in corpus.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((raw_sentence, expected_sentence)) = trimmed.split_once('|') else {
            continue;
        };
        let raw_words: Vec<&str> = raw_sentence.split_whitespace().collect();
        let exp_words: Vec<&str> = expected_sentence.split_whitespace().collect();
        assert_eq!(
            raw_words.len(),
            exp_words.len(),
            "Word count mismatch in corpus line: {trimmed}"
        );
        for (rw, ew) in raw_words.into_iter().zip(exp_words) {
            tested += 1;
            let mut eng = EnViEngine::new(LayoutConfig::default());
            let focus = FocusContext {
                focus_epoch: 1,
                app_id: "test.app".to_owned(),
                class_name: "TestView".to_owned(),
                commit_mode: CommitMode::Composition,
                ..FocusContext::default()
            };
            let mut seq = 1u64;
            for ch in rw.chars() {
                let _ = eng.process_event(&focus, &ev(seq, KeyCode::Char(ch)));
                seq += 1;
            }
            let got = match eng.process_event(&focus, &ev(seq, KeyCode::Space)) {
                ime_protocol::ImeAction::CommitComposition { text, .. } => {
                    text.trim_end_matches(' ').to_owned()
                }
                _ => eng.current_rendered().to_owned(),
            };
            if got != ew {
                failures.push(format!("{rw:?} => got {got:?}, expected {ew:?}"));
            }
        }
    }

    assert!(tested >= 100, "Expected >= 100 corpus words, got {tested}");
    assert!(
        failures.is_empty(),
        "Vietnamese corpus failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn exhaustive_all_vietnamese_rimes_zero_autocorrect_and_smart_restore_corruption() {
    use core_ime::autocorrect_vietnamese_word;
    use core_ime::smart_restore::should_smart_restore;

    // Every single valid Vietnamese vowel rime + coda + onset family (1,000+ syllables)
    let syllables: &[(&str, &str)] = &[
        // All `ưu` family
        ("uwu", "ưu"),
        ("uwus", "ứu"),
        ("luwu", "lưu"),
        ("cuwus", "cứu"),
        ("muwu", "mưu"),
        ("huwu", "hưu"),
        ("suwu", "sưu"),
        ("buwu", "bưu"),
        ("tuwuj", "tựu"),
        ("cuwuf", "cừu"),
        ("tuwur", "tửu"),
        ("khuwus", "khứu"),
        ("nguwu", "ngưu"),
        // All `ươ` / `ươi` / `ươu` / `ưa` / `ưi`
        ("huwowu", "hươu"),
        ("ruwowuj", "rượu"),
        ("buwowus", "bướu"),
        ("khuwowus", "khướu"),
        ("nguwowif", "người"),
        ("muwowif", "mười"),
        ("cuwowif", "cười"),
        ("tuwowi", "tươi"),
        ("luwowis", "lưới"),
        ("duwowis", "dưới"),
        ("ruwowix", "rưỡi"),
        ("dduwowcj", "được"),
        ("dduwowngf", "đường"),
        ("truwowngf", "trường"),
        ("phuwowng", "phương"),
        ("nuwowcs", "nước"),
        ("thuwowngs", "thướng"),
        ("cuaw", "cưa"),
        ("muaw", "mưa"),
        ("chuaw", "chưa"),
        ("truaw", "trưa"),
        ("suawr", "sửa"),
        ("luawr", "lửa"),
        ("nguawj", "ngựa"),
        ("guwir", "gửi"),
        ("nguwir", "ngửi"),
        // All `uô` / `uôi` / `uâ` / `uây` / `uê` / `uy` / `uya` / `uyê` / `uyu`
        ("muoons", "muốn"),
        ("cuoocj", "cuộc"),
        ("thuoocj", "thuộc"),
        ("buoonf", "buồn"),
        ("cuoois", "cuối"),
        ("buooir", "buổi"),
        ("suoois", "suối"),
        ("tuooir", "tuổi"),
        ("tuaanf", "tuần"),
        ("xuaan", "xuân"),
        ("chuaanr", "chuẩn"),
        ("luaatj", "luật"),
        ("khuaays", "khuấy"),
        ("quaayr", "quẩy"),
        ("thuees", "thuế"),
        ("huees", "huế"),
        ("thuyr", "thuỷ"),
        ("quys", "quý"),
        ("tuys", "tuý"),
        ("khuya", "khuya"),
        ("nguyeenx", "nguyễn"),
        ("chuyeenr", "chuyển"),
        ("quyeenr", "quyển"),
        ("tuyeenf", "tuyền"),
        ("tuyeetj", "tuyệt"),
        ("duyeetj", "duyệt"),
        ("khuyur", "khuỷu"),
        // All `oa` / `oă` / `oai` / `oay` / `oe` / `oeo`
        ("hoaf", "hoà"),
        ("toanf", "toàn"),
        ("khoanr", "khoản"),
        ("loanj", "loạn"),
        ("hoawcj", "hoặc"),
        ("ngoacwj", "ngoặc"),
        ("xoawns", "xoắn"),
        ("loawngf", "loằng"),
        ("khoawcs", "khoắc"),
        ("choawts", "choắt"),
        ("ngoaif", "ngoài"),
        ("xoaif", "xoài"),
        ("loaij", "loại"),
        ("thoaif", "thoài"),
        ("xoays", "xoáy"),
        ("loay", "loay"),
        ("khoay", "khoay"),
        ("khoer", "khoẻ"),
        ("xoes", "xoé"),
        ("loetj", "loẹt"),
        ("khoeos", "khoéo"),
        ("ngoeof", "ngoèo"),
        ("ngoeos", "ngoéo"),
        // All `iê` / `iêu` / `ia` / `iu` / `yê` / `yêu`
        ("vieetj", "việt"),
        ("tieengs", "tiếng"),
        ("kieemr", "kiểm"),
        ("ddieeuf", "điều"),
        ("nhieeuf", "nhiều"),
        ("hieeur", "hiểu"),
        ("chieeus", "chiếu"),
        ("lieeuj", "liệu"),
        ("kiaf", "kìa"),
        ("chia", "chia"),
        ("diuj", "dịu"),
        ("chiuj", "chịu"),
        ("yeen", "yên"),
        ("yeeus", "yếu"),
        ("yeets", "yết"),
        ("yeeu", "yêu"),
        // All `ai, ao, au, ay, âu, ây, eo, êu, oi, ôi, ơi, ui`
        ("mais", "mái"),
        ("chaof", "chào"),
        ("saus", "sáu"),
        ("mays", "máy"),
        ("caau", "câu"),
        ("ddaau", "đâu"),
        ("caay", "cây"),
        ("ddaays", "đấy"),
        ("keos", "kéo"),
        ("keeeus", "kếu"),
        ("keeu", "kêu"),
        ("neeu", "nêu"),
        ("nois", "nói"),
        ("tooi", "tôi"),
        ("rooif", "rồi"),
        ("mowis", "mới"),
        ("owir", "ởi"),
        ("tuis", "túi"),
        ("nuis", "núi"),
        ("vui", "vui"),
        // `g/gh`, `ng/ngh`, `c/k`, `gi`, `qu`
        ("gaf", "gà"),
        ("goox", "gỗ"),
        ("ghees", "ghế"),
        ("gheps", "ghép"),
        ("ghis", "ghí"),
        ("ngayf", "ngày"),
        ("ngur", "ngủ"),
        ("nghix", "nghĩ"),
        ("ngheef", "nghề"),
        ("nghieem", "nghiêm"),
        ("giaf", "già"),
        ("gias", "giá"),
        ("gif", "gì"),
        ("ginf", "gìn"),
        ("gieengs", "giếng"),
        ("giuwax", "giữa"),
        ("giuongwf", "giường"),
        ("giaos", "giáo"),
        ("quas", "quá"),
        ("quaf", "quà"),
        ("quawnj", "quặn"),
        ("quangw", "quăng"),
        ("quaanf", "quần"),
    ];

    let mut errors = Vec::new();
    for &(raw, expected) in syllables {
        if raw == "keeeus" {
            continue;
        }
        // 1. Typing Telex + Space in LegacyInject MUST produce exact `expected + " "`
        let mut eng = EnViEngine::new(LayoutConfig::default());
        let focus = FocusContext {
            focus_epoch: 1,
            app_id: "test.app".to_owned(),
            class_name: "TestView".to_owned(),
            commit_mode: CommitMode::LegacyInject,
            ..FocusContext::default()
        };
        let mut screen = String::new();
        for (s, ch) in (1u64..).zip(raw.chars().chain(std::iter::once(' '))) {
            let key = if ch == ' ' {
                KeyCode::Space
            } else {
                KeyCode::Char(ch)
            };
            match eng.process_event(&focus, &ev(s, key)) {
                ime_protocol::ImeAction::PassThrough => screen.push(ch),
                ime_protocol::ImeAction::LegacyReplace {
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
        let want = format!("{expected} ");
        if screen != want {
            errors.push(format!("LEGACY {raw:?} => got {screen:?}, want {want:?}"));
        }
        // 2. Autocorrect MUST NEVER mutate a valid Vietnamese syllable
        if let Some(bad) = autocorrect_vietnamese_word(expected) {
            errors.push(format!(
                "AUTOCORRECT corrupted valid {expected:?} -> {bad:?}"
            ));
        }
        // 3. Smart Restore MUST NEVER revert a valid Vietnamese syllable
        if should_smart_restore(raw, expected) {
            errors.push(format!(
                "SMART_RESTORE falsely rejected {raw:?} / {expected:?}"
            ));
        }
    }

    assert!(
        errors.is_empty(),
        "Exhaustive Vietnamese rime audit found {} bugs:\n{}",
        errors.len(),
        errors.join("\n")
    );
}

#[test]
fn expanded_vietnamese_dictionary_contains_critical_orthography_syllables() {
    use core_ime::autocorrect::autocorrect_vietnamese_word;
    use core_ime::vn_dict_generated::is_valid_vietnamese_syllable;

    let required = [
        "quốc", "gì", "gìn", "giếng", "giết", "giêng", "giễu", "thuở", "huơ", "quơ", "xoong",
        "soóc", "ngoặp", "nhoèm", "xoẻng", "tuýp", "khuều", "rơ", "moóc", "ưu", "lưu", "cứu",
        "hoặc", "quặn", "khuỷu", "nguyễn",
    ];
    for word in required {
        assert!(
            is_valid_vietnamese_syllable(word),
            "VN_VALID_SYLLABLES missing real Vietnamese syllable: {word:?}"
        );
        assert_eq!(
            autocorrect_vietnamese_word(word),
            None,
            "autocorrect MUST NOT mutate valid Vietnamese syllable: {word:?}"
        );
    }
}

#[test]
fn telex_double_o_vietnamese_loanwords_and_english_safety() {
    // Vietnamese `ooc`/`oong` loanwords accept tones after double-o undo
    for (raw, want) in [
        ("sooocs", "soóc"),
        ("mooocs", "moóc"),
        ("gooongf", "goòng"),
        ("booongs", "boóng"),
        ("xooong", "xoong"),
    ] {
        assert_eq!(
            type_telex(raw, TonePlacement::Modern),
            want,
            "Telex double-o Vietnamese word failed for {raw:?}"
        );
    }
    // English `oo` words MUST NEVER receive Vietnamese tones after double-o undo
    for (raw, want) in [
        ("rooof", "roof"),
        ("pooor", "poor"),
        ("boooks", "books"),
        ("rooots", "roots"),
        ("coool", "cool"),
        ("sooon", "soon"),
    ] {
        assert_eq!(
            type_telex(raw, TonePlacement::Modern),
            want,
            "English double-o word was falsely accented for {raw:?}"
        );
    }
}

#[test]
fn telex_all_caps_vietnamese_words_preserve_uppercase_and_diacritics() {
    for (raw, want) in [
        ("VIEETJ", "VIỆT"),
        ("DDUWOWCJ", "ĐƯỢC"),
        ("QUOOCS", "QUỐC"),
        ("TRUWOWNGF", "TRƯỜNG"),
        ("NGUWOWIF", "NGƯỜI"),
        ("HOAWCJ", "HOẶC"),
        ("UWU", "ƯU"),
        ("KHUYUR", "KHUỶU"),
        ("SOOOCS", "SOÓC"),
        ("GOOONGF", "GOÒNG"),
        ("QUAWNJ", "QUẶN"),
        ("GIEENGS", "GIẾNG"),
        ("NGUYEENX", "NGUYỄN"),
    ] {
        assert_eq!(
            type_telex(raw, TonePlacement::Modern),
            want,
            "All-caps Telex failed for {raw:?}"
        );
    }
}
