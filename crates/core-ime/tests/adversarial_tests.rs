// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Tình huống xấu: mỗi dòng là chuỗi phím người dùng bấm và chữ phải hiện trên màn hình.
//! Ký hiệu: `<` Backspace · `←` di chuyển con trỏ · `⌘` phím tắt (Cmd+A…) · `⌥` Option+Backspace
//! · `⏎` Enter · `⇥` Tab · `◎` click / đổi cửa sổ.

use core_ime::VietImeEngine;
use ime_protocol::*;

fn run(keys: &str) -> String {
    let mut eng = VietImeEngine::new(LayoutConfig::default());
    let mut focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut screen = String::new();
    for (seq, ch) in (1u64..).zip(keys.chars()) {
        let mut modifiers = KeyModifiers::default();
        let key = match ch {
            ' ' => KeyCode::Space,
            '<' => KeyCode::Backspace,
            '←' => KeyCode::Navigation,
            '⏎' => KeyCode::Enter,
            '⇥' => KeyCode::Tab,
            '⌘' => {
                modifiers.meta = true;
                KeyCode::Char('a')
            }
            '⌥' => {
                modifiers.alt = true;
                KeyCode::Backspace
            }
            '◎' => {
                focus.focus_epoch += 1;
                eng.reset_word();
                continue;
            }
            c => KeyCode::Char(c),
        };
        let ev = InputEvent {
            epoch: EpochToken::new(focus.focus_epoch, seq),
            timestamp_ms: seq * 60,
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key,
            modifiers,
            is_synthetic: false,
        };
        match eng.process_event(&focus, &ev) {
            ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                for _ in 0..backspaces {
                    screen.pop();
                }
                screen.push_str(&text);
            }
            ImeAction::PassThrough => match ch {
                '<' => {
                    screen.pop();
                }
                '←' | '⌘' | '⌥' => {}
                c => screen.push(c),
            },
            _ => {}
        }
    }
    screen
}

fn check(cases: &[(&str, &str)]) {
    let bad: Vec<String> = cases
        .iter()
        .filter(|(keys, want)| run(keys) != *want)
        .map(|(keys, want)| format!("{keys:?}: ra {:?}, muốn {want:?}", run(keys)))
        .collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn capitals_and_fast_shift() {
    check(&[
        ("Thoangr ", "Thoảng "),
        ("THoangr ", "THoảng "),
        ("THOANGR ", "THOẢNG "),
        ("thoangR ", "thoảng "),
        ("DDI ", "ĐI "),
        ("DDawks Lawks ", "Đắk Lắk "),
        ("Vieetj Nam ", "Việt Nam "),
        ("NGUOWIF ", "NGƯỜI "),
    ]);
}

#[test]
fn tone_placed_anywhere_and_changed() {
    check(&[
        ("tosan ", "toán "),
        ("tasn ", "tán "),
        ("toans ", "toán "),
        ("toansf ", "toàn "),
        ("toansz ", "toan "),
        ("banr thuawf did ", "bản thừa đi "),
        ("dduowcj ", "được "),
        ("duowcjd ", "được "),
        ("thirnh thoangr ", "thỉnh thoảng "),
    ]);
}

#[test]
fn double_key_undo_gives_literal_letters() {
    check(&[
        ("ass ", "as "),
        // Telex chuẩn: bấm phím dấu hai lần là bỏ dấu và lấy đúng một chữ cái.
        ("off ", "of "),
        ("thoangrr ", "thoangr "),
        ("ddd ", "dd "),
        ("aaa ", "aa "),
        ("www ", "ww "),
    ]);
}

#[test]
fn punctuation_and_symbols_glued_to_words() {
    check(&[
        ("chaof, banj. ", "chào, bạn. "),
        ("(chaof) ", "(chào) "),
        ("\"chaof\" ", "\"chào\" "),
        ("vieetj-nam ", "việt-nam "),
        ("vieetj/anh ", "việt/anh "),
        ("dduowcj? Coos! ", "được? Cố! "),
        ("nhes... ", "nhé... "),
        ("toi 2 giowf ", "toi 2 giờ "),
    ]);
}

#[test]
fn technical_text_stays_literal() {
    check(&[
        ("https://google.com ", "https://google.com "),
        ("npm install ", "npm install "),
        ("git push ", "git push "),
        ("user@mail.com ", "user@mail.com "),
        ("snake_case ", "snake_case "),
        ("useState ", "useState "),
        ("--force ", "--force "),
        ("index.js ", "index.js "),
    ]);
}

#[test]
fn editing_with_backspace() {
    check(&[
        ("chaof<<<<chaof ", "chào "),
        ("chaof<<<<<<<<<chaof ", "chào "),
        ("<<<<chaof ", "chào "),
        ("chaof <<<<<<<<<<<<xin ", "xin "),
        ("tieen <s ", "tiến "),
        ("tieen , <<<s ", "tiến "),
        ("tieen.<s ", "tiến "),
        ("tieen roi<<<<s ", "tiến "),
        ("mootj hai <<<<<s ", "mốt "),
        ("tieenq< s<<s ", "tiến "),
        ("war <<<<tieengs ", "tiếng "),
        ("tieengs<<<<<tieengs ", "tiếng "),
    ]);
}

#[test]
fn caret_moves_shortcuts_and_window_switches_forget_previous_words() {
    // Con trỏ có thể đã đi chỗ khác: không được sửa chữ cũ nữa.
    check(&[
        ("tieen ←<s ", "tiêns "),
        ("tieen ⌘<s ", "tiêns "),
        ("tieen ◎<s ", "tiêns "),
        ("tieen ⌥<s ", "tiêns "),
        ("tieen⏎<s ", "tiêns "),
        ("tieen⇥<s ", "tiêns "),
        ("chaof◎s ", "chàos "),
        // Chữ gõ sau khi dời con trỏ là từ mới, dấu áp vào chính nó.
        ("cha←of ", "chaò "),
    ]);
}

#[test]
fn very_long_tokens_never_eat_earlier_text() {
    let long = "q".repeat(200);
    let keys = format!("tieen {long} ");
    assert_eq!(run(&keys), format!("tiên {long} "));
    // Xóa hết chuỗi dài: không được lấy nhầm từ đứng trước làm từ đang gõ.
    let erase = "<".repeat(201);
    let keys = format!("tieen {long} {erase}s");
    assert_eq!(run(&keys), "tiên s");
}
