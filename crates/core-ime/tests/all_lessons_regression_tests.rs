// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Comprehensive cross-platform regression suite covering EVERY historical bug in `docs/LESSONS.md`.
//! Runs on Ubuntu, macOS-15, and Windows CI runners on every push.

use core_ime::EnViEngine;
use ime_protocol::{
    CommitMode, EpochToken, FocusContext, ImeAction, InputEvent, InputMethod, KeyCode,
    KeyModifiers, LayoutConfig, TonePlacement,
};

fn type_sequence(engine: &mut EnViEngine, keys: &str, mode: CommitMode) -> String {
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
            ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                for _ in 0..backspaces {
                    let _ = out.pop();
                }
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
    if mode == CommitMode::Composition {
        out.push_str(engine.current_rendered());
    }
    out
}

#[test]
fn all_historical_vietnamese_and_english_lessons_never_regress() {
    let mut telex = EnViEngine::new(LayoutConfig {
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
        ("thuowr ", "thuở "),
        ("huow ", "huơ "),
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
        // Chủ dự án chốt 25/12/2026: "vả" thắng `var`; dòng code trong trình soạn code vẫn giữ `var`.
        ("var ", "vả "),
        ("Var ", "Vả "),
        ("varr ", "var "),
        ("for ", "for "),
        ("git ", "git "),
        ("ssh ", "ssh "),
        ("sql ", "sql "),
        ("--release ", "--release "),
        ("$HOME ", "$HOME "),
        // Vietnamese-first free-order Telex (classic IME standard): valid Vietnamese syllables
        // always take priority (`lát/rét/tét/bét/mót/sót/lít/hót`), and double-key undo (`lasst`)
        // yields raw English (`last`).
        ("lats ", "lát "),
        ("last ", "lát "),
        ("lasst ", "last "),
        ("sots ", "sót "),
        ("sost ", "sót "),
        ("sort ", "sort "),
        ("rets ", "rét "),
        ("rest ", "rét "),
        ("tets ", "tét "),
        ("test ", "tét "),
        ("bets ", "bét "),
        ("best ", "bét "),
        ("mots ", "mót "),
        ("most ", "mót "),
        ("list ", "lít "),
        ("host ", "hót "),
    ];

    // BoundedDictionary clear(), remove(), control-char sanitization & smart-case lookup
    assert!(telex
        .dictionary_mut()
        .insert("vn".to_owned(), "việt nam".to_owned())
        .is_ok());
    assert_eq!(
        telex.dictionary_mut().lookup_smart_case("vn").as_deref(),
        Some("việt nam")
    );
    assert_eq!(
        telex.dictionary_mut().lookup_smart_case("Vn").as_deref(),
        Some("Việt nam")
    );
    assert_eq!(
        telex.dictionary_mut().lookup_smart_case("VN").as_deref(),
        Some("VIỆT NAM")
    );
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

    // Charset regression: macOS NFD normalization + UPPERCASE TCVN3 + full toned VNI Windows
    let nfd_viet = "Vie\u{0302}\u{0323}t"; // NFD "Việt"
    assert_eq!(
        core_ime::charset::normalize_vietnamese_nfd_to_nfc(nfd_viet),
        "Việt"
    );
    let tcvn_upper = core_ime::unicode_to_tcvn3("VIỆT NAM");
    assert!(
        !tcvn_upper.contains('Ệ'),
        "TCVN3 must convert uppercase Vietnamese vowels"
    );
    let vni_toned = core_ime::unicode_to_vni_windows("Tiếng Việt Ưu Tú");
    assert!(!vni_toned.contains('ế') && !vni_toned.contains('ệ') && !vni_toned.contains('Ư'));

    // Autocorrect regression: Title-case `Gế` -> `Ghế` (never `GHế`), `Ngĩ` -> `Nghĩ`, and `c/k` orthography
    assert_eq!(
        core_ime::autocorrect_vietnamese_word("Gế").as_deref(),
        Some("Ghế")
    );
    assert_eq!(
        core_ime::autocorrect_vietnamese_word("GẾ").as_deref(),
        Some("GHẾ")
    );
    assert_eq!(
        core_ime::autocorrect_vietnamese_word("Ngĩ").as_deref(),
        Some("Nghĩ")
    );
    assert_eq!(
        core_ime::autocorrect_vietnamese_word("cế").as_deref(),
        Some("kế")
    );
    assert_eq!(
        core_ime::autocorrect_vietnamese_word("kó").as_deref(),
        Some("có")
    );

    // MAX_WORD_CHARS (>64 chars) long URL/token regression: char 65+ MUST stay PassThrough
    telex.reset_word();
    let long_url = "https://github.com/npst6/EnVi/releases/download/v0.9.16/very-long-vieetj-path ";
    let url_out = type_sequence(&mut telex, long_url, CommitMode::LegacyInject);
    assert!(
        !url_out.contains("việt"),
        "Long URL >64 chars must never transform Vietnamese mid-token: got `{url_out}`"
    );

    for (raw, expected) in telex_cases {
        telex.reset_word();
        let got = type_sequence(&mut telex, raw, CommitMode::Composition);
        assert_eq!(got, expected, "Telex regression on `{raw}`");
    }

    // VNI regression: consumed tone digits must not trigger code Smart Restore
    let mut vni = EnViEngine::new(LayoutConfig {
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
    let mut telex = EnViEngine::new(LayoutConfig {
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
    let mut vni = EnViEngine::new(LayoutConfig {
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

#[test]
fn fuzz_2000_random_keystroke_sequences_never_panic_or_exceed_cap() {
    let mut state: u64 = 0x5EED_CAFE_BABE_1234;
    let mut next_u64 = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        state
    };
    let alphabet: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789[]/.-_ :";
    for method in [InputMethod::Telex, InputMethod::Vni, InputMethod::Viqr] {
        let cfg = LayoutConfig {
            method,
            ..LayoutConfig::default()
        };
        let mut engine = EnViEngine::new(cfg);
        let focus = FocusContext {
            app_id: "fuzz".to_owned(),
            class_name: "fuzz".to_owned(),
            focus_epoch: 1,
            commit_mode: CommitMode::LegacyInject,
            is_secure_input: false,
            is_remote_session: false,
        };
        let mut seq = 1u64;
        for _ in 0..700 {
            let len = (next_u64() % 28) + 1;
            for _ in 0..len {
                let r = next_u64();
                let key = if r % 11 == 0 {
                    KeyCode::Backspace
                } else if r % 17 == 0 {
                    KeyCode::Space
                } else {
                    KeyCode::Char(alphabet[(r as usize) % alphabet.len()] as char)
                };
                let ev = InputEvent {
                    epoch: EpochToken::new(1, seq),
                    timestamp_ms: seq * 10,
                    rtt_ms: 0,
                    scan_code: 0,
                    virtual_key: 0,
                    key,
                    modifiers: KeyModifiers::default(),
                    is_synthetic: false,
                };
                seq += 1;
                let action = engine.process_event(&focus, &ev);
                if let ImeAction::LegacyReplace { backspaces, .. } = action {
                    assert!(backspaces <= engine.config().max_backspaces_cap);
                }
            }
            engine.reset_word();
        }
    }
}

/// 25/12/2026: gõ "viejt" thiếu một chữ "e" ra "viẹt". Trước phụ âm cuối, "ie" và "yê" thiếu mũ hay "ươ"
/// thiếu một móc đều không phải tiếng Việt nên chỉ có một cách sửa.
#[test]
fn missing_hat_or_horn_before_final_consonant_is_restored() {
    for (typed, want) in [
        ("viẹt", "việt"),
        ("Viẹt", "Việt"),
        ("tiéng", "tiếng"),
        ("điẻm", "điểm"),
        ("nhièu", "nhiều"),
        ("chuyẻn", "chuyển"),
        ("đuợc", "được"),
        ("đưọc", "được"),
        ("nguời", "người"),
        ("trưòng", "trường"),
    ] {
        assert_eq!(
            core_ime::autocorrect::autocorrect_vietnamese_word(typed).as_deref(),
            Some(want),
            "{typed}"
        );
    }
    for kept in ["thuở", "huơ", "ghẹt", "mẹ", "xoèn", "khoẻ", "giẹp", "quở"] {
        assert_eq!(
            core_ime::autocorrect::autocorrect_vietnamese_word(kept),
            None,
            "{kept}"
        );
    }
}

/// 25/12/2026: hồi quy 3 lỗi bộ lõi:
/// 1. Bấm `z` xóa dấu rồi gõ tiếp tiếng Anh (`ermz` + `ail` → `email`), nhưng `quartz` vẫn giữ đúng.
/// 2. `baroa` không biến dạng thành `baỏa` (vần 3 nguyên âm bắt đầu bằng `a`/`e` không tồn tại).
/// 3. Từ tiếng Anh nhiều âm tiết có chữ đôi `ff`/`rr`/`ss` + nguyên âm (`buffer`, `error`, `coffee`,
///    `office`, `message`, `session`, `issue`, `asset`, `array`, `sorry`, `worry`, `carry`, `current`,
///    `correct`, `possible`, `different`, `offer`, `effort`, `effect`, `mirror`, `missing`) không bị nuốt chữ.
#[test]
fn fixes_z_remove_tone_then_english_baroa_and_double_letter_english() {
    let mut telex = EnViEngine::new(LayoutConfig {
        method: InputMethod::Telex,
        tone_placement: TonePlacement::Modern,
        smart_restore: true,
        auto_correct: true,
        ..LayoutConfig::default()
    });
    for (typed, want) in [
        ("ermzail ", "email "),
        ("quartz ", "quartz "),
        ("baroa ", "baroa "),
        ("buffer ", "buffer "),
        ("error ", "error "),
        ("coffee ", "coffee "),
        ("office ", "office "),
        ("message ", "message "),
        ("session ", "session "),
        ("issue ", "issue "),
        ("asset ", "asset "),
        ("array ", "array "),
        ("sorry ", "sorry "),
        ("worry ", "worry "),
        ("carry ", "carry "),
        ("current ", "current "),
        ("correct ", "correct "),
        ("possible ", "possible "),
        ("different ", "different "),
        ("offer ", "offer "),
        ("effort ", "effort "),
        ("effect ", "effect "),
        ("mirror ", "mirror "),
        ("missing ", "missing "),
        // Vẫn giữ các ca hoàn tác có chủ ý: `off` → `of`, `lasst` → `last`.
        ("off ", "of "),
        ("lasst ", "last "),
        // 25/12/2026 (ENVI_QUET_DU=1): `thuxowr ` (lỡ chạm phím dấu trước `owr`) phải ra `thuở `, không bị tách thành `thu xở `.
        ("hoaf binhf, thuxowr ", "hoà bình, thuở "),
    ] {
        for mode in [CommitMode::Composition, CommitMode::LegacyInject] {
            telex.reset_word();
            let got = type_sequence(&mut telex, typed, mode);
            assert_eq!(got, want, "mode={mode:?} typed={typed:?}");
        }
    }
}

/// Kiểm thử hồi quy: ở chế độ `Composition`, xóa lùi qua dấu cách không được kéo lại từ đã chốt
/// vào preedit (nếu kéo lại sẽ nhân đôi thành `"xinxín"` trên IBus/Android).
#[test]
fn composition_backspace_after_space_does_not_duplicate_committed_word() {
    let mut engine = EnViEngine::new(LayoutConfig::default());
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let mut seq = 1u64;
    let mut send = |key: KeyCode| {
        let ev = InputEvent {
            epoch: EpochToken::new(1, seq),
            timestamp_ms: seq * 20,
            rtt_ms: 1,
            scan_code: 0,
            virtual_key: 0,
            key,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        seq += 1;
        engine.process_event(&focus, &ev)
    };
    for c in ['x', 'i', 'n'] {
        let _ = send(KeyCode::Char(c));
    }
    assert!(matches!(
        send(KeyCode::Space),
        ImeAction::CommitComposition { ref text, .. } if text == "xin "
    ));
    // Bấm Backspace để xóa dấu cách vừa chốt: phải trả PassThrough và KHÔNG hồi sinh "xin" vào preedit.
    assert!(matches!(send(KeyCode::Backspace), ImeAction::PassThrough));
    // Gõ tiếp 's' chỉ tạo preedit "s", tuyệt đối không tạo "xín" chồng lên "xin" đã chốt.
    assert!(matches!(
        send(KeyCode::Char('s')),
        ImeAction::UpdatePreedit { ref text, .. } if text == "s"
    ));
    assert_eq!(engine.current_rendered(), "s");
}

/// Kiểm thử hồi quy: sự kiện đến lệch thứ tự (`seq <= last_seq` trong cùng `focus_epoch`) phải bị bỏ qua.
#[test]
fn out_of_order_seq_within_same_epoch_is_ignored() {
    let mut engine = EnViEngine::new(LayoutConfig::default());
    let focus = FocusContext {
        focus_epoch: 7,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    let make = |seq: u64, ch: char| InputEvent {
        epoch: EpochToken::new(7, seq),
        timestamp_ms: seq * 10,
        rtt_ms: 1,
        scan_code: 0,
        virtual_key: 0,
        key: KeyCode::Char(ch),
        modifiers: KeyModifiers::default(),
        is_synthetic: false,
    };
    let _ = engine.process_event(&focus, &make(5, 'c'));
    let _ = engine.process_event(&focus, &make(6, 'a'));
    // Sự kiện trễ có seq=4 < last_seq=6 phải bị bỏ qua (`NoOp`), không làm méo từ đang gõ.
    assert!(matches!(
        engine.process_event(&focus, &make(4, 'z')),
        ImeAction::NoOp
    ));
    assert_eq!(engine.current_rendered(), "ca");
}

/// Kiểm thử hồi quy Tầng 4: `auto_to_unicode` chuyển chuẩn TCVN3 ở dải `0xC6..=0xFE` (`tiếng việt`),
/// giữ nguyên Latin-1 (`bà có cá, cô bé`) & tiếng Pháp (`hôtel`); VNI `d99` -> `d9`, VIQR `ddd` -> `dd`;
/// `recall_active_word` + Backspace ở chế độ `Composition` chỉ xóa 1 ký tự cuối thay vì xóa cả từ.
#[test]
fn tier4_tcvn3_auto_vni_viqr_undo_and_composition_recall_backspace() {
    use core_ime::charset::auto_to_unicode;
    use core_ime::unicode_to_tcvn3;
    for sample in ["tiếng việt", "học sinh", "những", "một tiếng việt", "tốt"] {
        let tcvn3 = unicode_to_tcvn3(sample);
        assert_eq!(auto_to_unicode(&tcvn3), sample, "tcvn3 sample={sample}");
    }
    assert_eq!(auto_to_unicode("mét"), "mét");
    assert_eq!(auto_to_unicode("bà có cá, cô bé"), "bà có cá, cô bé");
    assert_eq!(auto_to_unicode("hôtel"), "hôtel");

    // VNI `d99` -> `d9` và VIQR `ddd` -> `dd`.
    let mut vni = EnViEngine::new(LayoutConfig {
        method: InputMethod::Vni,
        ..LayoutConfig::default()
    });
    assert_eq!(
        type_sequence(&mut vni, "d99 ", CommitMode::LegacyInject),
        "d9 "
    );
    let mut viqr = EnViEngine::new(LayoutConfig {
        method: InputMethod::Viqr,
        ..LayoutConfig::default()
    });
    assert_eq!(
        type_sequence(&mut viqr, "ddd ", CommitMode::LegacyInject),
        "dd "
    );

    // `recall_active_word` + Backspace trong `Composition` chỉ xóa 1 ký tự cuối (`chào` -> `chà`).
    let mut comp = EnViEngine::new(LayoutConfig::default());
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    comp.recall_active_word("chào");
    let bs = InputEvent {
        epoch: EpochToken::new(1, 1),
        timestamp_ms: 10,
        rtt_ms: 1,
        scan_code: 0,
        virtual_key: 0,
        key: KeyCode::Backspace,
        modifiers: KeyModifiers::default(),
        is_synthetic: false,
    };
    assert!(matches!(
        comp.process_event(&focus, &bs),
        ImeAction::UpdatePreedit { ref text, .. } if text == "chà"
    ));
}

/// Chữ đôi Telex bị hoàn tác (26/12): "pass." ra "pas." vì dấu nối dính vào từ; "offline", "offshore",
/// "affront" mất một chữ "f". "off" -> "of" là hoàn tác cố ý nên giữ nguyên.
#[test]
fn doubled_letter_english_survives_connectors_and_off_compounds() {
    for (typed, want) in [
        ("pass. ", "pass. "),
        ("pass: ", "pass: "),
        ("pass.com ", "pass.com "),
        ("pass-x ", "pass-x "),
        ("pass_id ", "pass_id "),
        ("pass@a.vn ", "pass@a.vn "),
        ("pass123 ", "pass123 "),
        ("offline ", "offline "),
        ("Offline. ", "Offline. "),
        ("offload ", "offload "),
        ("offloading ", "offloading "),
        ("offside ", "offside "),
        ("offsite ", "offsite "),
        ("offshore ", "offshore "),
        ("offstage ", "offstage "),
        ("offscreen ", "offscreen "),
        ("offroad ", "offroad "),
        ("offpeak ", "offpeak "),
        ("affront ", "affront "),
        // Không được đổi các ca hoàn tác cố ý và chữ Việt.
        ("off ", "of "),
        ("off. ", "of. "),
        ("offten ", "often "),
        ("ass ", "as "),
        ("ddax. ", "đã. "),
        ("cas. ", "cá. "),
    ] {
        let mut engine = EnViEngine::new(LayoutConfig::default());
        assert_eq!(
            type_sequence(&mut engine, typed, CommitMode::LegacyInject),
            want,
            "{typed}"
        );
    }
}

/// Xóa đi viết lại sau khi gõ nhầm và phím tắt copy/dán không được làm lệch chữ trên màn hình.
#[test]
fn delete_mistyped_word_and_retype_never_corrupts_screen() {
    for (typed, want) in [
        // Gõ nhầm cuối từ -> xóa 1-2 ký tự -> gõ lại
        ("vieetj\x08\x08\x08\x08vieets ", "viết "),
        ("khoong\x08\x08\x08asc ", "khác "),
        // Gõ nhầm cả từ sau 1 từ đúng -> xóa sạch từ sai -> gõ từ mới
        ("tooi vowis\x08\x08\x08vaf ", "tôi và "),
        // Gõ sai thành chữ thô -> xóa 1 ký tự khôi phục tiếng Việt -> gõ tiếp
        ("dduowcjk\x08 ", "được "),
        // Xóa qua dấu cách vào từ cũ -> xóa hết từ cũ -> gõ từ mới
        ("xinchao \x08\x08\x08\x08\x08\x08\x08\x08chaof ", "chào "),
    ] {
        let mut engine = EnViEngine::new(LayoutConfig::default());
        assert_eq!(
            type_sequence(&mut engine, typed, CommitMode::LegacyInject),
            want,
            "xóa đi viết lại sai trên `{typed:?}`"
        );
    }

    // Mô phỏng kéo bôi đen xóa hoặc giữ lì Backspace (`reset_word`) rồi gõ tiếp: không xóa lẹm chữ trước.
    let mut engine = EnViEngine::new(LayoutConfig::default());
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let _ = type_sequence(&mut engine, "tooi vowis", CommitMode::LegacyInject);
    engine.reset_word();
    assert_eq!(
        type_sequence(&mut engine, "vaf ", CommitMode::LegacyInject),
        "và "
    );

    // Ctrl+C / Meta+C giữa lúc đang gõ dở phải trả PassThrough và reset sạch bộ đệm.
    let _ = type_sequence(&mut engine, "vieet", CommitMode::LegacyInject);
    let ctrl_c = InputEvent {
        epoch: EpochToken::new(1, 999),
        timestamp_ms: 9990,
        rtt_ms: 1,
        scan_code: 0,
        virtual_key: 0x43,
        key: KeyCode::Char('c'),
        modifiers: KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        },
        is_synthetic: false,
    };
    assert!(matches!(
        engine.process_event(&focus, &ctrl_c),
        ImeAction::PassThrough
    ));
    assert!(engine.current_rendered().is_empty());
}
