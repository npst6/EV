// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Tình huống xấu: gõ loạn, xóa lùi, click đổi ô giữa từ. Bộ gõ không được xóa lấn sang chữ có sẵn.

#![forbid(unsafe_code)]

use core_ime::VietImeEngine;
use ime_protocol::*;

const KEYS: &[u8] = b"aaaeeooouuiiydddwwssffrrxxjjzcghmnptqkbvl1234567890[]./-_ABDEOW";
const OLD_TEXT: &str = "chu co san ";

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn run(method: InputMethod, mode: CommitMode, seed: u64) -> Result<(), String> {
    let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut eng = VietImeEngine::new(LayoutConfig {
        method,
        ..LayoutConfig::default()
    });
    let mut focus = FocusContext {
        focus_epoch: 1,
        commit_mode: mode,
        ..FocusContext::default()
    };
    let mut screen = String::from(OLD_TEXT);
    // Số ký tự do phiên gõ hiện tại đưa lên màn hình: trần được phép xóa.
    let mut own = 0usize;
    let mut log = String::new();
    for seq in 1..400u64 {
        let roll = next(&mut rng) % 100;
        if roll < 3 {
            focus.focus_epoch += 1;
            screen = String::from(OLD_TEXT);
            own = 0;
            log.push_str("<click>");
            continue;
        }
        let (key, ch) = match roll {
            3..=14 => (KeyCode::Space, Some(' ')),
            15..=24 => (KeyCode::Backspace, None),
            _ => {
                let c = KEYS[(next(&mut rng) as usize) % KEYS.len()] as char;
                (KeyCode::Char(c), Some(c))
            }
        };
        match ch {
            Some(c) => log.push(c),
            None => log.push_str("<bs>"),
        }
        let ev = InputEvent {
            epoch: EpochToken::new(focus.focus_epoch, seq),
            timestamp_ms: seq * 40,
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        match eng.process_event(&focus, &ev) {
            ImeAction::PassThrough => match ch {
                Some(c) => {
                    screen.push(c);
                    own += 1;
                }
                None => {
                    screen.pop();
                    own = own.saturating_sub(1);
                }
            },
            ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                if backspaces > own {
                    return Err(format!("xoa lan {backspaces} > {own}: seed {seed} {log}"));
                }
                for _ in 0..backspaces {
                    screen.pop();
                }
                own = own - backspaces + text.chars().count();
                screen.push_str(&text);
            }
            ImeAction::SafeCommitText { text, .. } => {
                own += text.chars().count();
                screen.push_str(&text);
            }
            _ => {}
        }
        if mode == CommitMode::LegacyInject && !screen.ends_with(eng.current_rendered()) {
            return Err(format!(
                "man hinh lech bo dem '{}' vs '{screen}': seed {seed} {log}",
                eng.current_rendered()
            ));
        }
        // Xóa lùi ăn vào chữ cũ là thao tác của người dùng, không phải của bộ gõ.
        if screen.chars().count() < OLD_TEXT.len() {
            screen = String::from(OLD_TEXT);
            own = 0;
            focus.focus_epoch += 1;
        }
    }
    Ok(())
}

#[test]
fn random_typing_never_deletes_foreign_text_or_desyncs() {
    let mut failures = Vec::new();
    for seed in 1..4000u64 {
        for method in [InputMethod::Telex, InputMethod::Vni] {
            for mode in [CommitMode::LegacyInject, CommitMode::SafeCommit] {
                if let Err(e) = run(method, mode, seed) {
                    if failures.len() < 8 {
                        failures.push(format!("{method:?}/{mode:?} {e}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Gõ "as", hai dấu cách, xóa một, gõ "f": con trỏ còn cách từ cũ một dấu cách nên không được sửa dấu từ đó.
#[test]
fn backspace_after_double_space_does_not_recall_previous_word() {
    let mut eng = VietImeEngine::new(LayoutConfig::default());
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut screen = String::new();
    let keys = [Some('a'), Some('s'), Some(' '), Some(' '), None, Some('f')];
    for (seq, ch) in (1u64..).zip(keys) {
        let key = match ch {
            Some(' ') => KeyCode::Space,
            Some(c) => KeyCode::Char(c),
            None => KeyCode::Backspace,
        };
        let ev = InputEvent {
            epoch: EpochToken::new(1, seq),
            timestamp_ms: seq * 150,
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        match (eng.process_event(&focus, &ev), ch) {
            (ImeAction::PassThrough, Some(c)) => screen.push(c),
            (ImeAction::PassThrough, None) => {
                screen.pop();
            }
            (
                ImeAction::LegacyReplace {
                    backspaces, text, ..
                },
                _,
            ) => {
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.push_str(&text);
            }
            _ => {}
        }
    }
    assert_eq!(screen, "á f");
}

/// Gõ cả chuỗi phím như người dùng ('<' là Backspace) rồi trả về chữ trên màn hình.
fn typed(keys: &str) -> String {
    let mut eng = VietImeEngine::new(LayoutConfig::default());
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
            c => KeyCode::Char(c),
        };
        let ev = InputEvent {
            epoch: EpochToken::new(1, seq),
            timestamp_ms: seq * 150,
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key,
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        match eng.process_event(&focus, &ev) {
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

#[test]
fn open_uo_without_coda_is_not_horned_twice() {
    assert_eq!(typed("thuowr "), "thuở ");
    assert_eq!(typed("THUOWR "), "THUỞ ");
    assert_eq!(typed("huow, "), "huơ, ");
    // Có âm cuối thì vẫn là ươ.
    assert_eq!(typed("thuowng "), "thương ");
    assert_eq!(typed("dduowcj "), "được ");
    assert_eq!(typed("nguowif "), "người ");
}

#[test]
fn backspace_recalls_word_after_punctuation() {
    assert_eq!(typed("chao,<s "), "cháo ");
    assert_eq!(typed("chao.<f "), "chào ");
}

#[test]
fn common_tech_tokens_are_restored() {
    assert_eq!(typed("beep "), "beep ");
    assert_eq!(typed("/usr/"), "/usr/");
}

/// Gõ nhầm một phím làm từ bị trả về chữ thô: xóa phím đó phải lấy lại đúng chữ tiếng Việt trước đó.
#[test]
fn deleting_the_typo_keeps_typing_vietnamese() {
    assert_eq!(typed("tieenb<gs "), "tiếng ");
    assert_eq!(typed("vieeb<tj "), "việt ");
    assert_eq!(typed("dduob<wcj "), "được ");
    assert_eq!(typed("hafq< "), "hà ");
    assert_eq!(typed("phongfn< "), "phòng ");
    assert_eq!(typed("tieenbk<<gs "), "tiếng ");
    assert_eq!(typed("Tieenb<gs "), "Tiếng ");
}

#[test]
fn highland_place_names_are_not_restored() {
    assert_eq!(typed("DDawks Lawks "), "Đắk Lắk ");
    assert_eq!(typed("pawks "), "pắk ");
    assert_eq!(typed("hawk awk gawk "), "hawk awk gawk ");
    assert_eq!(typed("axit "), "axit ");
}

/// Lỡ bấm cách giữa từ: xóa ký tự thừa rồi xóa dấu cách vẫn bỏ dấu tiếp được cho từ trước.
#[test]
fn stray_space_inside_word_can_be_undone() {
    assert_eq!(typed("thoang r<<r "), "thoảng ");
    assert_eq!(typed("tieen gs<<<gs "), "tiếng ");
}

/// Tin dài: xóa lùi qua nhiều từ rồi sửa dấu vẫn phải ra tiếng Việt (mỗi `<` là một Backspace).
#[test]
fn editing_reaches_back_across_several_words() {
    assert_eq!(typed("tieen roi <<<<<s "), "tiến ");
    assert_eq!(typed("tieen roi nhe <<<<<<<<<s "), "tiến ");
    assert_eq!(typed("thoang, roi. <<<<<<<r "), "thoảng ");
    // Hai dấu cách: xóa đủ cả hai mới quay lại từ trước.
    assert_eq!(typed("tieen  roi <<<<<<s "), "tiến ");
    // Từ được trả về tiếng Anh ở giữa không làm mất các từ trước nó.
    assert_eq!(typed("tieen beep <<<<<<s "), "tiến ");
    // Từ vừa được sửa "ươ" thành "uơ" vẫn sửa tiếp được.
    assert_eq!(typed("thuowr roi <<<<<<<<<thuowr "), "thuở ");
}

/// Bấm cách nhầm giữa chừng: xóa dấu cách rồi gõ tiếp phải như chưa từng bấm.
#[test]
fn typing_on_after_deleting_a_stray_space_is_like_never_pressing_it() {
    assert_eq!(typed("tuow <ng "), "tương ");
    assert_eq!(typed("law <jng "), "lặng ");
    assert_eq!(typed("taw <st "), "tắt ");
    assert_eq!(typed("muows <t "), "mướt ");
    assert_eq!(typed("duowj <c "), "dược ");
    // Chỉ xóa dấu cách rồi cách lại thì chữ trên màn hình giữ nguyên.
    assert_eq!(typed("law < "), "law ");
    assert_eq!(typed("thuowr < "), "thuở ");
}

/// Xóa một chữ của từ mượn thì chỉ mất đúng chữ đó, không tự biến thành tiếng Việt.
#[test]
fn deleting_from_an_english_or_loan_word_removes_exactly_one_letter() {
    assert_eq!(typed("canxi<<xi "), "canxi ");
    assert_eq!(typed("natri<<ri "), "natri ");
    assert_eq!(typed("mangan<<an "), "mangan ");
}

/// Sau khi xóa, phím kế tiếp phải ghép từ đúng chữ đang thấy trên màn hình.
#[test]
fn typing_after_backspace_builds_on_what_is_visible() {
    assert_eq!(typed("tieengs<<<eengs "), "tiếng ");
    assert_eq!(typed("giowis<<owis "), "giới ");
    assert_eq!(typed("thuyr<y "), "thuy ");
}

/// Mũ chỉ nhảy qua nguyên âm khi vần có thật: `toio` → tôi, nhưng `khoao` không phải "khôa".
#[test]
fn circumflex_never_builds_an_impossible_rhyme() {
    assert_eq!(typed("khoao ngoaos ngoafo "), "khoao ngoáo ngoào ");
    assert_eq!(
        typed("toio caua taya tieue muono khuaya "),
        "tôi câu tây tiêu muôn khuây "
    );
    assert_eq!(typed("banana anana "), "banana anana ");
}

/// Xóa dấu ngoặc / nháy / hai chấm sau từ rồi gõ dấu: vẫn sửa được từ trước.
#[test]
fn recall_works_across_brackets_and_quotes() {
    for mark in [")", "(", "\"", ":", "-", "'"] {
        assert_eq!(typed(&format!("chaof{mark}<s ")), "cháo ", "{mark}");
    }
}
