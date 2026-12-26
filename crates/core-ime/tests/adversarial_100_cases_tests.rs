// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Bộ kiểm thử đối kháng 110+ trường hợp xấu thực chiến (chưa từng gặp) phủ đủ 10 nhóm:
//! phím tắt đa nền tảng, xóa đi viết lại cực đoan, bôi đen/caret bẩn, lệch epoch/lag/thứ tự,
//! mật khẩu, điều khiển từ xa 2 chế độ, loạn kiểu gõ/HOA, URL/code dài, gõ tắt, và biên độ dị biệt.

use core_ime::EnViEngine;
use ime_protocol::{
    CommitMode, ConflictSignal, EpochToken, FocusContext, ImeAction, InputEvent, InputMethod,
    KeyCode, KeyModifiers, LayoutConfig, ResetReason,
};

fn default_focus(mode: CommitMode) -> FocusContext {
    FocusContext {
        app_id: "test.app".to_owned(),
        class_name: "Edit".to_owned(),
        focus_epoch: 1,
        commit_mode: mode,
        is_secure_input: false,
        is_remote_session: false,
    }
}

fn make_event(epoch: u64, seq: u64, key: KeyCode, modifiers: KeyModifiers) -> InputEvent {
    InputEvent {
        epoch: EpochToken::new(epoch, seq),
        timestamp_ms: seq * 10,
        rtt_ms: 2,
        scan_code: 0,
        virtual_key: 0,
        key,
        modifiers,
        is_synthetic: false,
    }
}

/// Mô phỏng màn hình thật cho `LegacyInject` (trả về chuỗi hiển thị và kiểm trần Backspace).
fn type_legacy(engine: &mut EnViEngine, seq_str: &str, focus: &FocusContext) -> String {
    let mut screen = String::new();
    for (seq, ch) in (1u64..).zip(seq_str.chars()) {
        let key = match ch {
            '\x08' => KeyCode::Backspace,
            ' ' => KeyCode::Space,
            '\n' => KeyCode::Enter,
            '\t' => KeyCode::Tab,
            other => KeyCode::Char(other),
        };
        let ev = make_event(focus.focus_epoch, seq, key, KeyModifiers::default());
        match engine.process_event(focus, &ev) {
            ImeAction::PassThrough => match key {
                KeyCode::Backspace => {
                    let _ = screen.pop();
                }
                KeyCode::Space => screen.push(' '),
                KeyCode::Enter => screen.push('\n'),
                KeyCode::Tab => screen.push('\t'),
                KeyCode::Char(c) => screen.push(c),
                _ => {}
            },
            ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                assert!(
                    backspaces <= engine.config().max_backspaces_cap,
                    "vượt trần backspaces={backspaces} trên `{seq_str:?}`"
                );
                for _ in 0..backspaces {
                    let _ = screen.pop();
                }
                screen.push_str(&text);
            }
            ImeAction::NoOp | ImeAction::ResetWord { .. } | ImeAction::YieldToApp { .. } => {}
            other => {
                assert!(
                    matches!(other, ImeAction::PassThrough),
                    "action không mong đợi ở LegacyInject: {other:?}"
                );
            }
        }
    }
    screen
}

/// Nhóm 1 (16 ca): Mọi tổ hợp phím tắt Copy/Paste/Undo/Cut/SelectAll/Xóa từ đa nền tảng giữa từ có dấu.
#[test]
fn group1_cross_platform_shortcuts_never_swallow_or_leak_word() {
    let focus = default_focus(CommitMode::LegacyInject);
    let mods = [
        (
            "Ctrl+C",
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
            KeyCode::Char('c'),
        ),
        (
            "Ctrl+V",
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
            KeyCode::Char('v'),
        ),
        (
            "Ctrl+X",
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
            KeyCode::Char('x'),
        ),
        (
            "Ctrl+A",
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
            KeyCode::Char('a'),
        ),
        (
            "Ctrl+Z",
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
            KeyCode::Char('z'),
        ),
        (
            "Ctrl+Y",
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
            KeyCode::Char('y'),
        ),
        (
            "Meta+C",
            KeyModifiers {
                meta: true,
                ..Default::default()
            },
            KeyCode::Char('c'),
        ),
        (
            "Meta+V",
            KeyModifiers {
                meta: true,
                ..Default::default()
            },
            KeyCode::Char('v'),
        ),
        (
            "Meta+X",
            KeyModifiers {
                meta: true,
                ..Default::default()
            },
            KeyCode::Char('x'),
        ),
        (
            "Meta+A",
            KeyModifiers {
                meta: true,
                ..Default::default()
            },
            KeyCode::Char('a'),
        ),
        (
            "Ctrl+Shift+C",
            KeyModifiers {
                ctrl: true,
                shift: true,
                ..Default::default()
            },
            KeyCode::Char('c'),
        ),
        (
            "Ctrl+Shift+V",
            KeyModifiers {
                ctrl: true,
                shift: true,
                ..Default::default()
            },
            KeyCode::Char('v'),
        ),
        (
            "Alt+C",
            KeyModifiers {
                alt: true,
                ..Default::default()
            },
            KeyCode::Char('c'),
        ),
        (
            "Ctrl+Alt+C",
            KeyModifiers {
                ctrl: true,
                alt: true,
                ..Default::default()
            },
            KeyCode::Char('c'),
        ),
        (
            "Ctrl+Backspace",
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
            KeyCode::Backspace,
        ),
        (
            "Alt+Backspace",
            KeyModifiers {
                alt: true,
                ..Default::default()
            },
            KeyCode::Backspace,
        ),
    ];
    for (name, m, key) in mods {
        let mut eng = EnViEngine::new(LayoutConfig::default());
        let _ = type_legacy(&mut eng, "nguwowfi", &focus);
        assert_eq!(eng.current_rendered(), "người", "{name}");
        let action = eng.process_event(&focus, &make_event(1, 99, key, m));
        assert!(
            matches!(action, ImeAction::PassThrough),
            "{name} phải PassThrough, nhận {action:?}"
        );
        assert!(
            eng.current_rendered().is_empty(),
            "{name} phải xóa sạch bộ đệm"
        );
    }
}

/// Nhóm 2 (16 ca): Viết nhầm -> xóa 1..nhiều ký tự / xóa lố -> viết tiếp cực đoan.
#[test]
fn group2_mistype_delete_retype_extreme_sequences() {
    let focus = default_focus(CommitMode::LegacyInject);
    let cases = [
        ("vieetj\x08\x08eecj ", "việc "),
        ("khoong\x08\x08\x08asc ", "khác "),
        ("nguwowfi\x08\x08\x08ayf ", "ngày "),
        ("dduowcj\x08\x08\x08ang ", "đang "),
        ("truwowngf\x08\x08\x08\x08er ", "trẻ "),
        ("chuyeenr\x08\x08\x08\x08\x08\x08chojn ", "chọn "),
        ("quyeenr\x08\x08eets ", "quyết "),
        ("dduowcjk\x08 ", "được "),
        ("vieetjk\x08 ", "việt "),
        ("tooi vowis\x08\x08\x08vaf ", "tôi và "),
        ("xin chaof \x08\x08\x08\x08\x08bajn ", "xin bạn "),
        ("tieengs vieetj \x08\x08\x08\x08\x08anh ", "tiếng anh "),
        // Xóa sạch rồi bấm dư thêm 5 Backspace, sau đó gõ từ mới có dấu
        ("looxi\x08\x08\x08\x08\x08\x08\x08\x08ddusng ", "đúng "),
        // Xóa dấu cách, sửa dấu từ trước rồi gõ tiếp từ sau
        ("tooi \x08s ddi ", "tối đi "),
        // Gõ sai thành 2 từ rồi xóa sạch cả 2 từ
        ("aaa bbb\x08\x08\x08\x08\x08\x08\x08\x08vieetj ", "việt "),
        // Gõ nhầm 1 ký tự rồi xóa và gõ lại ngay
        ("a\x08ddi ", "đi "),
    ];
    for (typed, want) in cases {
        let mut eng = EnViEngine::new(LayoutConfig::default());
        assert_eq!(
            type_legacy(&mut eng, typed, &focus),
            want,
            "sai ở `{typed:?}`"
        );
    }
}

/// Nhóm 3 (12 ca): Bôi đen xóa, phím điều hướng, Escape/Tab/Enter, và `recall_text_before_caret` dữ liệu bẩn.
#[test]
fn group3_selection_navigation_and_dirty_caret_recall() {
    let focus = default_focus(CommitMode::LegacyInject);
    // 5 ca phá ngữ cảnh giữa từ có dấu
    for key in [
        KeyCode::Escape,
        KeyCode::Navigation,
        KeyCode::Other,
        KeyCode::Tab,
        KeyCode::HotkeyPanicReset,
    ] {
        let mut eng = EnViEngine::new(LayoutConfig::default());
        let _ = type_legacy(&mut eng, "nguwowfi", &focus);
        let _ = eng.process_event(&focus, &make_event(1, 50, key, KeyModifiers::default()));
        assert!(eng.current_rendered().is_empty(), "{key:?} phải reset từ");
        // Chuyển sang focus_epoch mới hoặc reset seq hợp lệ để mô phỏng luồng sự kiện thật
        let mut next_focus = focus.clone();
        next_focus.focus_epoch = 2;
        assert_eq!(type_legacy(&mut eng, "ddepj ", &next_focus), "đẹp ");
    }

    // 7 ca `recall_text_before_caret` chứa emoji, NFD, zero-width, siêu dài, rỗng, \r\n
    let dirty_inputs = [
        "",
        "     ",
        "dòng 1\r\nxin chào 😀 việt",
        "vie\u{0302}\u{0323}t",
        "từ\u{200B}ẩn",
        &"a".repeat(120),
        "hello world 😀🚀✨ ",
    ];
    for text in dirty_inputs {
        let mut eng = EnViEngine::new(LayoutConfig::default());
        eng.recall_text_before_caret(text);
        let out = type_legacy(&mut eng, "vieetj ", &focus);
        assert!(out.ends_with("việt "), "caret bẩn `{text:?}` -> `{out:?}`");
    }
}

/// Nhóm 4 (10 ca): Lệch Focus Epoch, thứ tự seq đến trễ/đảo, Lag vượt ngưỡng, và phím giả synthetic.
#[test]
fn group4_epoch_drift_out_of_order_lag_and_synthetic() {
    let focus1 = default_focus(CommitMode::LegacyInject);
    let mut focus2 = focus1.clone();
    focus2.focus_epoch = 2;

    // 1. Sự kiện trễ của epoch 1 đến khi focus đã sang epoch 2
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let _ = type_legacy(&mut eng, "tieeng", &focus1);
    let stale = make_event(1, 99, KeyCode::Char('s'), KeyModifiers::default());
    assert!(matches!(
        eng.process_event(&focus2, &stale),
        ImeAction::ResetWord {
            reason: ResetReason::EpochMismatch,
            ..
        }
    ));

    // 2. Chuyển sang epoch 2 hợp lệ -> reset sạch, không sửa nhầm cửa sổ mới
    let fresh = make_event(2, 1, KeyCode::Char('a'), KeyModifiers::default());
    assert!(matches!(
        eng.process_event(&focus2, &fresh),
        ImeAction::PassThrough
    ));
    assert_eq!(eng.current_rendered(), "a");

    // 3-4. Seq đến ngược hoặc trùng lặp trong cùng epoch -> NoOp
    let _ = eng.process_event(
        &focus2,
        &make_event(2, 5, KeyCode::Char('n'), KeyModifiers::default()),
    );
    assert!(matches!(
        eng.process_event(
            &focus2,
            &make_event(2, 3, KeyCode::Char('h'), KeyModifiers::default())
        ),
        ImeAction::NoOp
    ));
    assert!(matches!(
        eng.process_event(
            &focus2,
            &make_event(2, 5, KeyCode::Char('h'), KeyModifiers::default())
        ),
        ImeAction::NoOp
    ));

    // 5-6. Lag đột biến vượt max_lag_ms khi đang gõ dở -> ResetWord(LagThresholdExceeded)
    let mut lag_ev = make_event(2, 6, KeyCode::Char('s'), KeyModifiers::default());
    lag_ev.rtt_ms = 500;
    assert!(matches!(
        eng.process_event(&focus2, &lag_ev),
        ImeAction::ResetWord {
            reason: ResetReason::LagThresholdExceeded,
            ..
        }
    ));
    assert!(eng.current_rendered().is_empty());

    // 7-8. Phím giả `is_synthetic = true` luôn NoOp (không bao giờ lặp hook vô hạn)
    let mut syn = make_event(2, 7, KeyCode::Char('a'), KeyModifiers::default());
    syn.is_synthetic = true;
    assert!(matches!(eng.process_event(&focus2, &syn), ImeAction::NoOp));
    let mut syn_bs = make_event(2, 8, KeyCode::Backspace, KeyModifiers::default());
    syn_bs.is_synthetic = true;
    assert!(matches!(
        eng.process_event(&focus2, &syn_bs),
        ImeAction::NoOp
    ));

    // 9-10. Conflict signals tự nhường app
    let mut c_eng = EnViEngine::new(LayoutConfig::default());
    let y = c_eng.report_conflict(
        &focus1,
        EpochToken::new(1, 10),
        ConflictSignal::DuplicateChar,
    );
    assert!(matches!(y, ImeAction::YieldToApp { .. }));
    assert!(c_eng.is_app_bypassed(&focus1));
}

/// Nhóm 5 (10 ca): Ô mật khẩu & bảo mật bộ nhớ chẩn đoán.
#[test]
fn group5_password_fields_and_redacted_diagnostics() {
    let mut pw_focus = default_focus(CommitMode::LegacyInject);
    pw_focus.is_secure_input = true;
    let passwords = [
        "P@ssw0rd!2026",
        "vieetjnam123",
        "ddawngjnhaapj",
        "Tr0ng#MatKhau",
        "a6e6o6u7d9",
        "super_secret_key",
        "1234567890",
        "PassW0rd$$",
        "ToiYeuVietNam!",
        "xinchao@gmail.com",
    ];
    for pw in passwords {
        let mut eng = EnViEngine::new(LayoutConfig::default());
        assert_eq!(type_legacy(&mut eng, pw, &pw_focus), pw);
        assert!(
            eng.diagnostic_snapshot()
                .iter()
                .all(|d| d.redacted_key == '*'),
            "lộ ký tự mật khẩu trong diagnostic!"
        );
    }
}

/// Nhóm 6 (10 ca): Điều khiển từ xa (`PassThroughToRemote` & `LocalSafeCommit`).
#[test]
fn group6_remote_desktop_passthrough_and_safe_commit() {
    // 5 ca PassThroughToRemote: mọi phím đi thẳng 100%
    let mut pt = default_focus(CommitMode::PassThrough);
    pt.is_remote_session = true;
    for app in [
        "mstsc.exe",
        "rustdesk.exe",
        "anydesk.exe",
        "chrome.remotedesktop.exe",
        "parsec",
    ] {
        pt.app_id = app.to_owned();
        let mut eng = EnViEngine::new(LayoutConfig::default());
        assert_eq!(type_legacy(&mut eng, "vieetj nam ", &pt), "vieetj nam ");
    }

    // 5 ca LocalSafeCommit: Backspace trong bộ đệm phải trả NoOp (không xóa lẹm từ trước trên máy từ xa)
    let mut safe = default_focus(CommitMode::SafeCommit);
    safe.is_remote_session = true;
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let mut seq = 1u64;
    for c in "tieengs".chars() {
        let act = eng.process_event(
            &safe,
            &make_event(1, seq, KeyCode::Char(c), KeyModifiers::default()),
        );
        seq += 1;
        assert!(matches!(act, ImeAction::NoOp));
    }
    // Xóa 2 ký tự trong bộ đệm SafeCommit -> vẫn NoOp
    for _ in 0..2 {
        let act = eng.process_event(
            &safe,
            &make_event(1, seq, KeyCode::Backspace, KeyModifiers::default()),
        );
        seq += 1;
        assert!(matches!(act, ImeAction::NoOp));
    }
    // Xóa hết bộ đệm rồi bấm Backspace thêm lần nữa -> mới PassThrough
    for _ in 0..10 {
        let _ = eng.process_event(
            &safe,
            &make_event(1, seq, KeyCode::Backspace, KeyModifiers::default()),
        );
        seq += 1;
    }
    let extra_bs = eng.process_event(
        &safe,
        &make_event(1, seq, KeyCode::Backspace, KeyModifiers::default()),
    );
    seq += 1;
    assert!(matches!(extra_bs, ImeAction::PassThrough));
    // Gõ từ mới và chốt ở Space -> SafeCommitText
    for c in "vieetj".chars() {
        let _ = eng.process_event(
            &safe,
            &make_event(1, seq, KeyCode::Char(c), KeyModifiers::default()),
        );
        seq += 1;
    }
    let commit = eng.process_event(
        &safe,
        &make_event(1, seq, KeyCode::Space, KeyModifiers::default()),
    );
    assert!(matches!(commit, ImeAction::SafeCommitText { ref text, .. } if text == "việt "));
}

/// Nhóm 7 (14 ca): Gõ HOA toàn bộ, HOA xen kẽ, chuyển kiểu Telex/VNI/VIQR giữa chừng.
#[test]
fn group7_uppercase_mixed_case_and_method_switching() {
    let focus = default_focus(CommitMode::LegacyInject);
    let telex_cases = [
        ("VIEETJ ", "VIỆT "),
        ("DDAAY ", "ĐÂY "),
        ("NGUWOWFI ", "NGƯỜI "),
        ("QUOOSC ", "QUỐC "),
        ("TRUWOWNGF ", "TRƯỜNG "),
        ("Vieetj ", "Việt "),
        // camelCase cố ý bảo vệ định danh lập trình (`ViEeTj` không bị phá dấu)
        ("ViEeTj ", "ViEeTj "),
    ];
    for (typed, want) in telex_cases {
        let mut eng = EnViEngine::new(LayoutConfig::default());
        assert_eq!(
            type_legacy(&mut eng, typed, &focus),
            want,
            "Telex HOA `{typed}`"
        );
    }

    let vni_cases = [
        ("tie6ng1 ", "tiếng "),
        ("d9u7o7c5 ", "được "),
        ("NGU7O7I2 ", "NGƯỜI "),
        ("a66 ", "a6 "),
    ];
    for (typed, want) in vni_cases {
        let mut eng = EnViEngine::new(LayoutConfig {
            method: InputMethod::Vni,
            ..LayoutConfig::default()
        });
        assert_eq!(type_legacy(&mut eng, typed, &focus), want, "VNI `{typed}`");
    }

    let viqr_cases = [
        ("vie^t. ", "việt "),
        ("dd ", "đ "),
        ("ddd ", "dd "),
        ("a(n ", "ăn "),
    ];
    for (typed, want) in viqr_cases {
        let mut eng = EnViEngine::new(LayoutConfig {
            method: InputMethod::Viqr,
            ..LayoutConfig::default()
        });
        assert_eq!(type_legacy(&mut eng, typed, &focus), want, "VIQR `{typed}`");
    }
}

/// Nhóm 8 (14 ca): URL siêu dài, đường dẫn, email, định danh mã nguồn và từ tiếng Anh dễ dính dấu.
#[test]
fn group8_urls_paths_emails_code_and_english_tokens() {
    let focus = default_focus(CommitMode::LegacyInject);
    let tokens = [
        "https://remotedesktop.google.com/access/session/abcdef1234567890_very_long_token ",
        "user.name+tag@company-domain.com ",
        "std::collections::HashMap ",
        "snake_case_variable ",
        "v1.0.51 ",
        "0xDEADBEEF ",
        "pass.com ",
        "offline ",
        "buffer ",
        "error ",
        "coffee ",
        "message ",
        "function ",
        "window ",
    ];
    for tok in tokens {
        let mut eng = EnViEngine::new(LayoutConfig::default());
        assert_eq!(
            type_legacy(&mut eng, tok, &focus),
            tok,
            "bị bóp méo `{tok}`"
        );
    }
}

/// Nhóm 9 (8 ca): Gõ tắt (Macros) + Smart Case + không bung nhầm ở Enter/Tab + `macros_only`.
#[test]
fn group9_macros_smart_case_and_macros_only() {
    let focus = default_focus(CommitMode::LegacyInject);
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let _ = eng
        .dictionary_mut()
        .insert("vn".to_owned(), "việt nam".to_owned());
    let _ = eng
        .dictionary_mut()
        .insert("log".to_owned(), "nhật ký".to_owned());

    assert_eq!(type_legacy(&mut eng, "vn ", &focus), "việt nam ");
    assert_eq!(type_legacy(&mut eng, "Vn ", &focus), "Việt nam ");
    assert_eq!(type_legacy(&mut eng, "VN ", &focus), "VIỆT NAM ");
    assert_eq!(type_legacy(&mut eng, "log ", &focus), "nhật ký ");
    // Enter / Tab không được bung macro ngoài ý muốn
    assert_eq!(type_legacy(&mut eng, "vn\n", &focus), "vn\n");
    assert_eq!(type_legacy(&mut eng, "vn\t", &focus), "vn\t");

    // `macros_only = true`: giữ tiếng Anh nguyên vẹn nhưng vẫn bung macro
    eng.set_config(LayoutConfig {
        macros_only: true,
        ..LayoutConfig::default()
    });
    assert_eq!(type_legacy(&mut eng, "vn ", &focus), "việt nam ");
    assert_eq!(type_legacy(&mut eng, "vieetj ", &focus), "vieetj ");
}

/// Nhóm 10 (10 ca): Biên độ dị biệt — ký tự điều khiển, ngoài BMP, siêu dài > 200 ký tự, Composition recall, RevertRaw lặp.
#[test]
fn group10_extreme_boundaries_unicode_and_composition_recall() {
    let focus = default_focus(CommitMode::LegacyInject);
    let mut eng = EnViEngine::new(LayoutConfig::default());

    // 1-3: Ký tự NUL, control, emoji/CJK/Cyrillic không bao giờ panic
    for ch in ['\0', '\x01', '😀', '漢', 'Ж'] {
        let _ = eng.process_event(
            &focus,
            &make_event(1, 1, KeyCode::Char(ch), KeyModifiers::default()),
        );
    }

    // 4: Chuỗi 200 ký tự liên tục không dấu cách rồi 200 Backspace -> không panic, không vượt cap
    let mut long_seq = "a".repeat(200);
    long_seq.push_str(&"\x08".repeat(200));
    long_seq.push_str("vieetj ");
    let mut eng2 = EnViEngine::new(LayoutConfig::default());
    let out = type_legacy(&mut eng2, &long_seq, &focus);
    assert!(
        out.ends_with("việt "),
        "sau chuỗi 200 ký tự + 200 BS: `{out:?}`"
    );

    // 5-6: Composition mode `recall_active_word` + Backspace + gõ lại dấu mới (`chào` -> BS -> `chà` -> `s` -> `chá`)
    let comp_focus = default_focus(CommitMode::Composition);
    let mut comp = EnViEngine::new(LayoutConfig::default());
    comp.recall_active_word("chào");
    let _ = comp.process_event(
        &comp_focus,
        &make_event(1, 1, KeyCode::Backspace, KeyModifiers::default()),
    );
    assert_eq!(comp.current_rendered(), "chà");
    let act = comp.process_event(
        &comp_focus,
        &make_event(1, 2, KeyCode::Char('s'), KeyModifiers::default()),
    );
    assert!(matches!(act, ImeAction::UpdatePreedit { ref text, .. } if text == "chá"));

    // 7-8: `HotkeyRevertRaw` lặp 3 lần liên tiếp trên `"việt"` -> trả về `"vieetj"` rồi idempotent NoOp
    let mut rev = EnViEngine::new(LayoutConfig::default());
    let _ = type_legacy(&mut rev, "vieetj", &focus);
    let r1 = rev.process_event(
        &focus,
        &make_event(1, 50, KeyCode::HotkeyRevertRaw, KeyModifiers::default()),
    );
    assert!(matches!(r1, ImeAction::LegacyReplace { .. }));
    assert_eq!(rev.current_rendered(), "vieetj");
    let r2 = rev.process_event(
        &focus,
        &make_event(1, 51, KeyCode::HotkeyRevertRaw, KeyModifiers::default()),
    );
    assert!(matches!(r2, ImeAction::NoOp));

    // 9-10: Gõ 1 ký tự rồi xóa lặp 30 lần không bao giờ lệch trạng thái
    let mut loop_eng = EnViEngine::new(LayoutConfig::default());
    let repeated = "a\x08".repeat(30) + "ddi ";
    assert_eq!(type_legacy(&mut loop_eng, &repeated, &focus), "đi ");
}
