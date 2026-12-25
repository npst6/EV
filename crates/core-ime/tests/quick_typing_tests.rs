//! Gõ nhanh và "chỉ gõ tắt" (khi đang ở tiếng Anh). Cả hai mặc định TẮT.

use core_ime::EnViEngine;
use ime_protocol::*;

fn run(config: LayoutConfig, keys: &str) -> String {
    drive(EnViEngine::new(config), keys)
}

fn drive(engine: EnViEngine, keys: &str) -> String {
    drive_in("", engine, keys)
}

fn drive_in(app_id: &str, mut engine: EnViEngine, keys: &str) -> String {
    let focus = FocusContext {
        focus_epoch: 1,
        app_id: app_id.to_owned(),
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
    let mut engine = EnViEngine::new(config);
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

/// Kiểm thử hồi quy gõ nhanh: `caks` -> `cách`, `FA` -> `PHA`, `banner` giữ nguyên tiếng Anh, `jif` -> `gì`.
#[test]
fn quick_typing_edge_cases_regression() {
    assert_eq!(quick("caks "), "cách ");
    assert_eq!(quick("FA "), "PHA ");
    assert_eq!(quick("banner "), "banner ");
    assert_eq!(quick("jif jinf JINF "), "gì gìn GÌN ");
    // Chữ HOA toàn bộ cho quick_coda (`CÁK` -> `CÁCH`, `TÍH` -> `TÍNH`, `TIẾG` -> `TIẾNG`).
    assert_eq!(quick("CAKS TISH TIEESG "), "CÁCH TÍNH TIẾNG ");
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

/// Chủ dự án chốt 25/12/2026: cùng một app vừa chat vừa viết code. Câu đang có chữ Việt thì ra "vả",
/// dòng code thì giữ `var`; ngoài trình soạn code luôn ra "vả".
#[test]
fn var_follows_the_line_being_typed() {
    let typed_in =
        |app: &str, keys: &str| drive_in(app, EnViEngine::new(LayoutConfig::default()), keys);
    let editors = [
        "com.microsoft.VSCode",
        "com.google.antigravity-ide",
        "com.apple.dt.Xcode",
        "Code.exe",
    ];
    for app in editors {
        // Viết code.
        assert_eq!(typed_in(app, "var x"), "var x", "{app}");
        assert_eq!(typed_in(app, "for (var i"), "for (var i", "{app}");
        // Chat.
        assert_eq!(typed_in(app, "nhowf var "), "nhờ vả ", "{app}");
        assert_eq!(
            typed_in(app, "vieecj nayf kho var "),
            "việc này kho vả ",
            "{app}"
        );
        // Ghi chú tiếng Việt xong xuống dòng viết code.
        assert_eq!(typed_in(app, "ghi chus\nvar "), "ghi chú\nvar ", "{app}");
    }
    for app in ["", "com.google.Chrome", "com.apple.Notes", "barcode.exe"] {
        assert_eq!(typed_in(app, "var "), "vả ", "{app}");
    }
}
