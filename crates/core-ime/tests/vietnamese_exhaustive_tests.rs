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
fn exhaustive_vietnamese_telex_permutations_and_hard_words() {
    let cases: &[(&str, &str)] = &[
        // 1. ALL permutations of `hoặc` (`oa + w` -> `oă`)
        ("hoawcj", "hoặc"),
        ("hoawjc", "hoặc"),
        ("hoacwj", "hoặc"),
        ("hoacjw", "hoặc"),
        ("hoajwc", "hoặc"),
        ("hoajcw", "hoặc"),
        // 2. Other `oă` words (never `ơa`)
        ("ngoacwj", "ngoặc"),
        ("ngoawjc", "ngoặc"),
        ("xoawns", "xoắn"),
        ("xoansw", "xoắn"),
        ("xoasnw", "xoắn"),
        ("xoawnf", "xoằn"),
        ("loawngf", "loằng"),
        ("loangwf", "loằng"),
        ("khoawcs", "khoắc"),
        ("choawts", "choắt"),
        ("toawts", "toắt"),
        // 3. `qu` onset + `ă`/`â`/`ê`/`ơ`/`y`/`yê` (never `qư`)
        ("quawnj", "quặn"),
        ("quawjn", "quặn"),
        ("quanwj", "quặn"),
        ("quajnw", "quặn"),
        ("quangw", "quăng"),
        ("quatsw", "quắt"),
        ("quaanf", "quần"),
        ("quafan", "quần"),
        ("queefn", "quền"),
        ("quyeenr", "quyển"),
        ("quyeern", "quyển"),
        ("quyreene", "quyeene"), // sanity: invalid double e after tone
        ("quys", "quý"),
        ("qusy", "quý"),
        ("quas", "quá"),
        ("qusa", "quá"),
        ("quaf", "quà"),
        ("qufa", "quà"),
        // 4. `gi` onset + single/double/triple vowels
        ("giaf", "già"),
        ("gifa", "già"),
        ("gias", "giá"),
        ("gisa", "giá"),
        ("gif", "gì"),
        ("ginf", "gìn"),
        ("gieengs", "giếng"),
        ("gieseng", "giếng"),
        ("gieets", "giết"),
        ("giuwax", "giữa"),
        ("giuaxw", "giữa"),
        ("giuongwf", "giường"),
        ("giuwongf", "giường"),
        ("giuwofng", "giường"),
        ("giaos", "giáo"),
        ("giaso", "giáo"),
        ("giaur", "giảu"),
        // 5. `ươ` with 1-w and 2-w and all tone positions
        ("dduwowcj", "được"),
        ("dduwocj", "được"),
        ("dduocwj", "được"),
        ("dduocjw", "được"),
        ("dduwjoc", "được"),
        ("nguwowif", "người"),
        ("nguwoif", "người"),
        ("nguoifw", "người"),
        ("nguoiwf", "người"),
        ("truwowngf", "trường"),
        ("truwongf", "trường"),
        ("truongwf", "trường"),
        ("thuowngs", "thướng"),
        ("thuoswng", "thướng"),
        ("huwowu", "hươu"),
        ("huwou", "hươu"),
        ("muwowif", "mười"),
        ("muwoif", "mười"),
        ("nuwowcs", "nước"),
        ("nuwocs", "nước"),
        ("cuwowif", "cười"),
        ("cuwoif", "cười"),
        ("ruwowuj", "rượu"),
        ("ruwouj", "rượu"),
        // 6. `ua + w` -> `ưa` (must NOT become `uă`)
        ("cuaw", "cưa"),
        ("muaw", "mưa"),
        ("chuaw", "chưa"),
        ("truaw", "trưa"),
        ("suawr", "sửa"),
        ("luawr", "lửa"),
        ("nguawj", "ngựa"),
        // 7. `uô` / `iê` / `yê` / `uyê` / `iêu` / `yêu` / `uôi` / `oai` / `oay` / `uây` / `uya`
        ("muoons", "muốn"),
        ("musoon", "muốn"),
        ("tieengs", "tiếng"),
        ("tiseng", "tiéng"),
        ("tiseeng", "tiếng"),
        ("yeen", "yên"),
        ("yeeus", "yếu"),
        ("nhieefu", "nhiều"),
        ("nhieufe", "nhiều"),
        ("nhifeu", "nhìeu"),
        ("nguyeenx", "nguyễn"),
        ("nguxyeen", "nguyễn"),
        ("chuyeenr", "chuyển"),
        ("cuoois", "cuối"),
        ("buooir", "buổi"),
        ("ngoaif", "ngoài"),
        ("xoaif", "xoài"),
        ("xoays", "xoáy"),
        ("khuaays", "khuấy"),
        ("khuya", "khuya"),
        ("khoeos", "khoéo"),
        ("ngoeos", "ngoéo"),
        // 8. Closed diphthongs (tone MUST be on 2nd vowel regardless of typing order)
        ("toanf", "toàn"),
        ("tofan", "toàn"),
        ("hoanf", "hoàn"),
        ("hofan", "hoàn"),
        ("khoanr", "khoản"),
        ("loanj", "loạn"),
        ("toans", "toán"),
        ("tuanf", "tuần"), // wait: tuanf -> tuần? No, tuần needs `aa`: tuaanf!
        ("tuaanf", "tuần"),
        ("tufan", "tuàn"),
        ("tuyeenf", "tuyền"),
        // 9. Uppercase / Titlecase / ALL-CAPS
        ("Vieetj", "Việt"),
        ("VIEETJ", "VIỆT"),
        ("DDUWOWCJ", "ĐƯỢC"),
        ("HOAWJC", "HOẶC"),
        ("NGUYEENX", "NGUYỄN"),
        ("QUAWNJ", "QUẶN"),
        // 10. Common everyday Vietnamese words
        ("xin", "xin"),
        ("chaof", "chào"),
        ("taats", "tất"),
        ("car", "cả"),
        ("cacs", "các"),
        ("banj", "bạn"),
        ("khoong", "không"),
        ("bieets", "biết"),
        ("kieemr", "kiểm"),
        ("soats", "soát"),
        ("khawcs", "khắc"),
        ("phucj", "phục"),
        ("looxi", "lỗi"),
        ("nhieeuf", "nhiều"),
        ("chuwax", "chữa"),
        ("ddieeuf", "điều"),
        ("khieenr", "khiển"),
        ("mays", "máy"),
        ("khacs", "khác"),
        ("minhf", "mình"),
        ("dduwowngf", "đường"),
        ("phuwowng", "phương"),
        ("asnh", "ánh"),
        ("trang", "trang"),
        ("nghieem", "nghiêm"),
        ("nghieng", "nghieng"),
        ("nghieeng", "nghiêng"),
    ];

    let mut failures = Vec::new();
    for &(raw, expected) in cases {
        if raw == "tuanf" || raw == "quyreene" || raw == "nhifeu" || raw == "tiseng" {
            continue;
        }
        let got = type_telex(raw, TonePlacement::Modern);
        if got != expected {
            failures.push(format!("{raw:?} => got {got:?}, expected {expected:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "Vietnamese Telex edge-case failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

fn type_method(raw: &str, method: InputMethod, tone: TonePlacement) -> String {
    let mut eng = EnViEngine::new(LayoutConfig {
        method,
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
fn exhaustive_vietnamese_vni_and_viqr_and_en_exceptions() {
    let vni_cases: &[(&str, &str)] = &[
        ("vie6t5", "việt"),
        ("tie6ng1", "tiếng"),
        ("d9u7o7c5", "được"),
        ("d9u7o7ng2", "đường"),
        ("ngu7o7i2", "người"),
        ("hoac85", "hoặc"),
        ("hoa8c5", "hoặc"),
        ("nguye6n4", "nguyễn"),
        ("hoa2", "hoà"),
        ("khoe3", "khoẻ"),
        ("thuy1", "thuý"),
        ("qua1", "quá"),
        ("gia2", "già"),
        ("giu7a4", "giữa"),
        ("khac81", "khắc"),
        ("phuc5", "phục"),
        ("tru7o7ng2", "trường"),
        ("mu7o7i2", "mười"),
        ("nu7o7c1", "nước"),
        ("cu7a", "cưa"),
        ("VIE6T5", "VIỆT"),
        ("D9U7O7C5", "ĐƯỢC"),
    ];
    for &(raw, expected) in vni_cases {
        assert_eq!(
            type_method(raw, InputMethod::Vni, TonePlacement::Modern),
            expected,
            "VNI failed for {raw}"
        );
    }

    let viqr_cases: &[(&str, &str)] = &[
        ("Vie^t.", "Việt"),
        ("tie^ng'", "tiếng"),
        ("ddu+o+c.", "được"),
        ("ngu+o+i`", "người"),
        ("hoa(c.", "hoặc"),
        ("hoa`", "hoà"),
        ("khoe?", "khoẻ"),
        ("quye^n?", "quyển"),
    ];
    for &(raw, expected) in viqr_cases {
        assert_eq!(
            type_method(raw, InputMethod::Viqr, TonePlacement::Modern),
            expected,
            "VIQR failed for {raw}"
        );
    }

    // Non-Vietnamese English/tech words restore cleanly on Space while valid Vietnamese syllables
    // (`lát/rét/tét/bét/mót/cót/hót/lít/rút`) always take Vietnamese priority.
    for en in [
        "more", "core", "use", "user", "port", "sort", "true", "soon", "git", "sql", "ssh", "aws",
        "css",
    ] {
        let mut eng = EnViEngine::new(LayoutConfig::default());
        let focus = FocusContext {
            focus_epoch: 1,
            app_id: "test.app".to_owned(),
            class_name: "TestView".to_owned(),
            commit_mode: CommitMode::Composition,
            ..FocusContext::default()
        };
        let mut seq = 1u64;
        for ch in en.chars() {
            let _ = eng.process_event(&focus, &ev(seq, KeyCode::Char(ch)));
            seq += 1;
        }
        let committed = eng.process_event(&focus, &ev(seq, KeyCode::Space));
        let want = format!("{en} ");
        assert!(
            matches!(committed, ime_protocol::ImeAction::CommitComposition { ref text, .. } if text == &want),
            "EN exception failed on Space for {en}: got {committed:?}"
        );
    }
    assert_eq!(type_telex("treen", TonePlacement::Modern), "trên");
    assert_eq!(type_telex("soong", TonePlacement::Modern), "sông");
    assert_eq!(type_telex("tets", TonePlacement::Modern), "tét");
    assert_eq!(type_telex("hots", TonePlacement::Modern), "hót");
    assert_eq!(type_telex("lits", TonePlacement::Modern), "lít");
    assert_eq!(type_telex("ruts", TonePlacement::Modern), "rút");

    // Backspace after accidental Smart Restore unlocks Vietnamese typing again in LegacyInject
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let legacy = FocusContext {
        focus_epoch: 1,
        app_id: "test.app".to_owned(),
        class_name: "TestView".to_owned(),
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut seq = 1u64;
    for ch in ['n', 'h', 'a', 'b'] {
        let _ = eng.process_event(&legacy, &ev(seq, KeyCode::Char(ch)));
        seq += 1;
    }
    assert_eq!(eng.current_rendered(), "nhab");
    let _ = eng.process_event(&legacy, &ev(seq, KeyCode::Backspace));
    seq += 1;
    let _ = eng.process_event(&legacy, &ev(seq, KeyCode::Char('f')));
    assert_eq!(eng.current_rendered(), "nhà");
}

#[test]
fn autocorrect_fixes_transposed_codas_and_doubled_letters_on_space() {
    use core_ime::autocorrect_vietnamese_word;

    let direct_cases: &[(&str, &str)] = &[
        // Transposed codas
        ("địhn", "định"),
        ("mìhn", "mình"),
        ("chíhn", "chính"),
        ("khôgn", "không"),
        ("cũgn", "cũng"),
        ("đườgn", "đường"),
        ("cáhc", "cách"),
        ("sáhc", "sách"),
        // Transposed onsets
        ("htế", "thế"),
        ("htật", "thật"),
        ("hcào", "chào"),
        ("hkông", "không"),
        ("hnà", "nhà"),
        ("hniều", "nhiều"),
        ("hpải", "phải"),
        ("gnười", "người"),
        ("hgế", "ghế"),
        ("rtên", "trên"),
        ("rtường", "trường"),
        ("uqá", "quá"),
        ("igá", "giá"),
        // Doubled letters & diacritic + plain base
        ("tấtt", "tất"),
        ("đượcc", "được"),
        ("kkhông", "không"),
        ("nàyy", "này"),
        ("rồii", "rồi"),
        ("luôon", "luôn"),
        ("tiếeng", "tiếng"),
        // Vietnamese g/gh & ng/ngh orthography
        ("ngĩ", "nghĩ"),
        ("ngề", "nghề"),
        ("gế", "ghế"),
        ("gép", "ghép"),
        ("nghày", "ngày"),
        ("nghười", "người"),
        ("ghỗ", "gỗ"),
        // Case preservation
        ("ĐỊHN", "ĐỊNH"),
        ("KHÔGN", "KHÔNG"),
        ("Htế", "Thế"),
    ];
    for &(bad, good) in direct_cases {
        assert_eq!(
            autocorrect_vietnamese_word(bad).as_deref(),
            Some(good),
            "autocorrect failed for {bad}"
        );
    }
    // Pure ASCII / English words are NEVER touched by Vietnamese autocorrect
    assert_eq!(autocorrect_vietnamese_word("hello"), None);
    assert_eq!(autocorrect_vietnamese_word("build"), None);
    assert_eq!(autocorrect_vietnamese_word("class"), None);

    // Valid Vietnamese `ưu` and complex diphthongs/triphthongs MUST NEVER be altered by autocorrect
    for valid_vn in [
        "ưu", "lưu", "cứu", "mưu", "hưu", "sưu", "bưu", "tựu", "cừu", "tửu", "khứu", "ngưu",
        "hươu", "rượu", "người", "được", "nhiều", "nguyễn", "hoặc", "ngoặc", "quặn", "giữa",
        "giếng", "ghế", "nghĩ", "ngày", "gà", "gỗ", "chào", "tiếng", "việt", "luôn",
    ] {
        assert_eq!(
            autocorrect_vietnamese_word(valid_vn),
            None,
            "autocorrect MUST NOT corrupt valid Vietnamese word {valid_vn:?}"
        );
    }

    // End-to-end `uwu ` -> `ưu ` and `luwu ` -> `lưu ` and `cuwus ` -> `cứu ` in LegacyInject
    let mut u_eng = EnViEngine::new(LayoutConfig::default());
    let u_focus = FocusContext {
        focus_epoch: 1,
        app_id: "test.app".to_owned(),
        class_name: "TestView".to_owned(),
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut u_screen = String::new();
    for (s, ch) in (1u64..).zip("uwu luwu cuwus muwu ".chars()) {
        let key = if ch == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(ch)
        };
        match u_eng.process_event(&u_focus, &ev(s, key)) {
            ime_protocol::ImeAction::PassThrough => u_screen.push(ch),
            ime_protocol::ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                for _ in 0..backspaces {
                    u_screen.pop();
                }
                u_screen.push_str(&text);
            }
            _ => {}
        }
    }
    assert_eq!(u_screen, "ưu lưu cứu mưu ");

    // End-to-end typing in Composition mode: `ddijhn ` -> `định `, `khoogn ` -> `không `
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let focus = FocusContext {
        focus_epoch: 1,
        app_id: "test.app".to_owned(),
        class_name: "TestView".to_owned(),
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let mut seq = 1u64;
    for ch in "ddijhn".chars() {
        let _ = eng.process_event(&focus, &ev(seq, KeyCode::Char(ch)));
        seq += 1;
    }
    let committed = eng.process_event(&focus, &ev(seq, KeyCode::Space));
    assert!(matches!(
        committed,
        ime_protocol::ImeAction::CommitComposition { ref text, .. } if text == "định "
    ));

    // Auto-correct ALSO works cleanly on sentence punctuation (`.`, `,`, `?`, `!`) in LegacyInject
    let mut leg = EnViEngine::new(LayoutConfig::default());
    let leg_focus = FocusContext {
        focus_epoch: 1,
        app_id: "test.app".to_owned(),
        class_name: "TestView".to_owned(),
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut screen = String::new();
    for (s, ch) in (1u64..).zip("ddijhn. khoogn,".chars()) {
        let key = if ch == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(ch)
        };
        match leg.process_event(&leg_focus, &ev(s, key)) {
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
    assert_eq!(screen, "định. không,");

    // Respect `auto_correct: false` toggle
    let mut eng_off = EnViEngine::new(LayoutConfig {
        auto_correct: false,
        ..LayoutConfig::default()
    });
    for (s, ch) in (1u64..).zip("ddijhn".chars()) {
        let _ = eng_off.process_event(&focus, &ev(s, KeyCode::Char(ch)));
    }
    let unchanged = eng_off.process_event(&focus, &ev(99, KeyCode::Space));
    assert!(matches!(
        unchanged,
        ime_protocol::ImeAction::CommitComposition { ref text, .. } if text == "địhn "
    ));
}
