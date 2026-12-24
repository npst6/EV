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
        // Dual-mode Telex: end-of-word tone yields Vietnamese (`lát/rét/tét/bét/mót/sót`),
        // while inline English spelling preserves English (`last/rest/test/best/most/sort`)
        ("lats ", "lát "),
        ("last ", "last "),
        ("sots ", "sót "),
        ("sort ", "sort "),
        ("rets ", "rét "),
        ("rest ", "rest "),
        ("tets ", "tét "),
        ("test ", "test "),
        ("bets ", "bét "),
        ("best ", "best "),
        ("mots ", "mót "),
        ("most ", "most "),
    ];

    // BoundedDictionary clear() and remove() must immediately reclaim bytes & remove deleted macros
    assert!(telex
        .dictionary_mut()
        .insert("vn".to_owned(), "Việt Nam".to_owned())
        .is_ok());
    assert!(telex.dictionary_mut().used_bytes() > 0);
    assert!(telex.dictionary_mut().remove("vn"));
    assert_eq!(telex.dictionary_mut().used_bytes(), 0);
    assert!(telex
        .dictionary_mut()
        .insert("ev".to_owned(), "EV IME".to_owned())
        .is_ok());
    telex.dictionary_mut().clear();
    assert!(telex.dictionary_mut().is_empty());
    assert_eq!(telex.dictionary_mut().used_bytes(), 0);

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

#[test]
fn vietnamese_all_vowel_clusters_and_uu_free_order_regression() {
    let mut telex = VietImeEngine::new(LayoutConfig {
        method: InputMethod::Telex,
        tone_placement: TonePlacement::Modern,
        smart_restore: true,
        auto_correct: true,
        ..LayoutConfig::default()
    });

    let telex_cases = [
        // All `ưu` forms (standard `uwu`, free-order `uuw`, tone-before-w `cuusw`, extended `wu`, uppercase, undo)
        ("uwu ", "ưu "),
        ("uuw ", "ưu "),
        ("Uuw ", "Ưu "),
        ("UUW ", "ƯU "),
        ("wu ", "ưu "),
        ("wus ", "ứu "),
        ("luuw ", "lưu "),
        ("LUUW ", "LƯU "),
        ("luwu ", "lưu "),
        ("cuuws ", "cứu "),
        ("cuusw ", "cứu "),
        ("cuwus ", "cứu "),
        ("cuwsu ", "cứu "),
        ("cuuwf ", "cừu "),
        ("buuw ", "bưu "),
        ("muuw ", "mưu "),
        ("huuw ", "hưu "),
        ("huuwx ", "hữu "),
        ("suuw ", "sưu "),
        ("suuwr ", "sửu "),
        ("tuuwj ", "tựu "),
        ("tuuwr ", "tửu "),
        ("nguuw ", "ngưu "),
        ("luuwj ", "lựu "),
        ("cuuwj ", "cựu "),
        ("luuww ", "luuw "),
        ("dduoww ", "đuow "),
        ("huoww ", "huow "),
        // `ươ` / `ươu` / `ươi` free-order
        ("dduocwj ", "được "),
        ("dduwocj ", "được "),
        ("nguoiwf ", "người "),
        ("nguwoif ", "người "),
        ("truongwf ", "trường "),
        ("truwongf ", "trường "),
        ("huouw ", "hươu "),
        ("huwowu ", "hươu "),
        ("ruoujw ", "rượu "),
        ("ruwouj ", "rượu "),
        ("buouws ", "bướu "),
        ("khuouws ", "khướu "),
        ("nuouws ", "nướu "),
        ("cuoiwf ", "cười "),
        ("muoiwf ", "mười "),
        ("buoiwr ", "bưởi "),
        ("nuocws ", "nước "),
        ("thuocwj ", "thược "),
        // `ưa` free-order
        ("muaw ", "mưa "),
        ("muwa ", "mưa "),
        ("cuawr ", "cửa "),
        ("cuwar ", "cửa "),
        ("luawr ", "lửa "),
        ("suawx ", "sữa "),
        ("chuaw ", "chưa "),
        ("nhuawj ", "nhựa "),
        ("thuawf ", "thừa "),
        ("giuawx ", "giữa "),
        ("giuwax ", "giữa "),
        // `uô` / `uôi`
        ("luoon ", "luôn "),
        ("muoon ", "muôn "),
        ("buoonf ", "buồn "),
        ("cuoois ", "cuối "),
        ("tuooir ", "tuổi "),
        ("chuoois ", "chuối "),
        // `iê` / `iêu` / `yê` / `yêu` / `uyê`
        ("tieengs ", "tiếng "),
        ("vieetj ", "việt "),
        ("mieenf ", "miền "),
        ("tieeu ", "tiêu "),
        ("chieeuf ", "chiều "),
        ("hieeur ", "hiểu "),
        ("yeeu ", "yêu "),
        ("yeen ", "yên "),
        ("khuyeen ", "khuyên "),
        ("chuyeenj ", "chuyện "),
        ("nguyeenx ", "nguyễn "),
        ("tuyeens ", "tuyến "),
        ("uyeen ", "uyên "),
        // `oa` / `oă` / `oe` / `oai` / `oay` / `uâ` (Modern tone: `hoà`, `khoẻ`, `thuý`)
        ("hoaf ", "hoà "),
        ("toans ", "toán "),
        ("hoawcj ", "hoặc "),
        ("xoawns ", "xoắn "),
        ("ngoawcj ", "ngoặc "),
        ("khoer ", "khoẻ "),
        ("thuys ", "thuý "),
        ("ngoaij ", "ngoại "),
        ("xoay ", "xoay "),
        ("xuaan ", "xuân "),
        ("tuaanf ", "tuần "),
        ("chuaanr ", "chuẩn "),
        // `qu` / `gi`
        ("quawnj ", "quặn "),
        ("quawng ", "quăng "),
        ("quow ", "quơ "),
        ("quowr ", "quở "),
        ("quaanf ", "quần "),
        ("quas ", "quá "),
        ("quyts ", "quýt "),
        ("quynhf ", "quỳnh "),
        ("quytj ", "quỵt "),
        ("quychj ", "quỵch "),
        ("quyuj ", "quỵu "),
        ("giaf ", "già "),
        ("giuwx ", "giữ "),
        ("giuwf ", "giừ "),
        ("giuongwf ", "giường "),
        // `oo` + `c/ng`
        ("sooocs ", "soóc "),
        ("mooocs ", "moóc "),
        ("gooongf ", "goòng "),
        // English `uu` words remain intact
        ("vacuum ", "vacuum "),
        ("continuum ", "continuum "),
    ];

    for (raw, expected) in telex_cases {
        telex.reset_word();
        let got = type_sequence(&mut telex, raw, CommitMode::Composition);
        assert_eq!(got, expected, "Telex vowel-cluster check failed on `{raw}`");
    }

    // VNI `ưu` regression
    let mut vni = VietImeEngine::new(LayoutConfig {
        method: InputMethod::Vni,
        tone_placement: TonePlacement::Modern,
        smart_restore: true,
        auto_correct: true,
        ..LayoutConfig::default()
    });
    for (raw, expected) in [
        ("uu7 ", "ưu "),
        ("luu7 ", "lưu "),
        ("cuu71 ", "cứu "),
        ("cuu17 ", "cứu "),
        ("tuu75 ", "tựu "),
        ("cuu72 ", "cừu "),
        ("huou7 ", "hươu "),
        ("a66 ", "a6 "),
        ("u77 ", "u7 "),
        ("a88 ", "a8 "),
        ("uo77 ", "uo7 "),
    ] {
        vni.reset_word();
        let got = type_sequence(&mut vni, raw, CommitMode::Composition);
        assert_eq!(got, expected, "VNI vowel-cluster check failed on `{raw}`");
    }
}
