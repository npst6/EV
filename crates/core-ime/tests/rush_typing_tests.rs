// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Gõ nhanh: phím lật thứ tự quanh dấu cách, hụt dấu cách; và không được sửa oan chữ gõ đúng.

#![forbid(unsafe_code)]

use core_ime::{EnViEngine, HeldKey, KeyPress};
use ime_protocol::*;

/// `fast`: mọi phím cách nhau 25 ms, dễ nhận nhầm là lật phím nhất.
fn typed(keys: &str, fast: bool) -> String {
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let focus = FocusContext {
        focus_epoch: 1,
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let mut screen: Vec<char> = Vec::new();
    for (i, c) in keys.chars().enumerate() {
        let seq = i as u64 + 1;
        let event = InputEvent {
            epoch: EpochToken::new(1, seq),
            timestamp_ms: seq * if fast { 25 } else { 160 },
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key: match c {
                ' ' => KeyCode::Space,
                '<' => KeyCode::Backspace,
                c => KeyCode::Char(c),
            },
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        match eng.process_event(&focus, &event) {
            ImeAction::PassThrough if c == '<' => {
                screen.pop();
            }
            ImeAction::PassThrough => screen.push(c),
            ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                screen.truncate(screen.len().saturating_sub(backspaces));
                screen.extend(text.chars());
            }
            _ => {}
        }
    }
    screen.into_iter().collect()
}

#[test]
fn space_rolled_over_its_neighbour_is_put_back() {
    for (keys, want) in [
        ("vieet jnam ", "việt nam "),
        ("anhy eeu ", "anh yêu "),
        ("an hyeeu ", "anh yêu "),
        ("vieet j ", "việt "),
        ("khoon gddi ", "không đi "),
        ("chafoa nh ", "chào anh "),
        // Sửa xong vẫn xóa lùi và gõ tiếp được.
        ("anhy eeu <s ", "anh yếu "),
    ] {
        assert_eq!(typed(keys, true), want, "{keys}");
    }
    // Gõ thong thả thì đó là chữ người dùng muốn.
    assert_eq!(typed("vieet jnam ", false), "viêt jnam ");
}

#[test]
fn a_missed_space_between_two_words_is_restored() {
    for (keys, want) in [
        ("chafo anhyeeu ", "chào anh yêu "),
        ("ddi khoongcos ", "đi không có "),
        ("ddi khoongcos, ", "đi không có, "),
        ("vaang emddi ", "vâng em đi "),
        // Chỉ có dấu thanh: tách được nhờ kho cặp từ hay đi liền.
        ("ddax xinchaof ", "đã xin chào "),
        ("ddax camrown ", "đã cảm ơn "),
        ("ddax disanr ", "đã di sản "),
        ("cos dduwowj ", "có đuợ "),
        ("vaang emddi <<<ddeen ", "vâng em đên "),
    ] {
        assert_eq!(typed(keys, false), want, "{keys}");
    }
    // Chưa có chữ Việt nào trong dòng thì có thể là mã hay tên riêng.
    assert_eq!(typed("anhyeeu ", false), "anhyeeu ");
}

const PLAIN: &str = "chafo anh em guwri laji baso gias hoom qua nhes tungf owi chieeuf nay maasy giowf \
hojp ddeer tooi baso moji nguwowfi khoong dduwowjc ddaau phari suwra laji casi nafy truwowsc ddax \
giaso vieen vaf hojc sinh ddeefu raast vui nguwowfi yeeu quee huwowng xem phim cungf bajn bef oongr \
quyeern sasch aasy owr treen keej cajnh casi quajt khuya roofi nguwr ddi mai conf daajy sowsm \
thanh toasn hoasa ddown bans hafng nhaajp kho xuaast kho coong nowj khasch hafng baro hafnh masy tisnh";

#[test]
fn text_typed_right_is_never_rewritten_even_in_a_burst() {
    let words: Vec<&str> = PLAIN.split_whitespace().collect();
    let single: Vec<String> = words
        .iter()
        .map(|w| typed(&format!("{w} "), false))
        .collect();
    let mut wrong = Vec::new();
    for (a, first) in words.iter().zip(&single) {
        for (b, second) in words.iter().zip(&single) {
            let got = typed(&format!("{a} {b} "), true);
            if got != format!("{first}{second}") {
                wrong.push(format!("{a} {b} = {got}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} sai: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(20)]
    );
}

#[test]
fn foreign_words_and_names_stay_as_typed() {
    let foreign = "facebook tiktok shopee lazada windows macbook iphone samsung docker github python \
canvas photoshop excel google chrome youtube gmail telegram zalo momo vietcombank techcombank deadline \
review manage frown immense hidden bamboo trainee downtown cooker server push login password website marketing online offline feedback meeting checklist template \
sale stock order invoice laptop monitor keyboard mouse gaming router switch camera printer scanner \
Tranvana lethib user2026 nguyenvanx minhanh sonytv asus acer lenovo logitech razer corsair kingston";
    let mut wrong = Vec::new();
    for word in foreign.split_whitespace() {
        for fast in [true, false] {
            let alone = typed(&format!("{word} "), fast);
            for lead in ["ddi", "mua", "dungf", "casi"] {
                let got = typed(&format!("ddax {lead} {word} "), fast);
                if !got.ends_with(&format!(" {alone}")) {
                    wrong.push(format!("{lead} {word} = {got}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} sai: {wrong:?}", wrong.len());
}

#[test]
fn everyday_english_never_comes_out_mangled() {
    let words = "win wins won't we way web worry wrong was merge photo sorry persistent system UX OS POS SOS ERP \
with week when where which while why work world write yes yet your zoom";
    for lead in ["", "ddax cos "] {
        for word in words.split_whitespace().filter(|w| !w.contains('\'')) {
            let got = typed(&format!("{lead}{word} "), false);
            assert!(got.ends_with(&format!("{word} ")), "{word} = {got}");
        }
    }
    // Chữ Việt gõ bằng "w" vẫn ra chữ Việt.
    assert_eq!(typed("wowcs muwa wngs ", false), "ước mưa ứng ");
}

#[test]
fn science_loanwords_are_not_split() {
    let mut wrong = Vec::new();
    for word in [
        "nitow", "hiddroo", "magiee", "heeli", "meetan", "mangan", "titan", "vitamin", "ooxi",
        "canxi", "natri", "kali",
    ] {
        for fast in [true, false] {
            let got = typed(&format!("ddax cos {word} "), fast);
            if got.split_whitespace().count() != 3 {
                wrong.push(format!("{word} = {got}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} sai: {wrong:?}", wrong.len());
}

/// Gõ với phím bị giữ: `+` là một nhịp lặp của phím ngay trước, cách 30 ms sau lần chờ đầu 225 ms.
fn typed_holding(keys: &str) -> String {
    let mut held = HeldKey::default();
    let (mut now, mut last, mut kept) = (0_u64, ' ', String::new());
    for c in keys.chars() {
        let is_repeat = c == '+';
        now += if is_repeat { 225 } else { 160 };
        if !is_repeat {
            last = c;
        }
        if held.press(u32::from(last), now, is_repeat) != KeyPress::Slip {
            kept.push(last);
        }
    }
    typed(&kept, false)
}

#[test]
fn holding_a_key_a_little_too_long_never_breaks_the_word() {
    for (keys, want) in [
        ("tuwj ddoongj+ ", "tự động "),
        ("chay+j ", "chạy "),
        ("cha+yj ", "chạy "),
        ("d+da neenf ", "đa nền "),
        ("dd+a neenf ", "đa nền "),
        ("nhes+ ", "nhé "),
        ("bas+o+ cas++o ", "báo cáo "),
    ] {
        assert_eq!(typed_holding(keys), want, "{keys}");
    }
}

#[test]
fn holding_on_purpose_still_repeats() {
    let mut held = HeldKey::default();
    assert_eq!(held.press(1, 1_000, false), KeyPress::Fresh);
    assert_eq!(held.press(1, 1_225, true), KeyPress::Slip);
    assert_eq!(held.press(1, 1_700, true), KeyPress::Held);
    // Nhịp lặp của phím chưa thấy bấm (vừa đổi cửa sổ) không phải lỡ tay trong từ này.
    assert_eq!(held.press(2, 1_710, true), KeyPress::Held);
}
