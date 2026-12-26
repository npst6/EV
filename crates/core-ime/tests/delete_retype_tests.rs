// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Gõ một từ, xóa lùi vài chữ rồi gõ tiếp thành từ khác: quét mọi âm tiết tiếng Việt.

#![forbid(unsafe_code)]

use core_ime::{is_valid_vietnamese_syllable, EnViEngine};
use ime_protocol::*;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const ONSETS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh",
    "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];
const NUCLEI: &[&str] = &[
    "a", "ă", "â", "e", "ê", "i", "o", "ô", "ơ", "u", "ư", "y", "ai", "ao", "au", "ay", "âu", "ây",
    "eo", "êu", "ia", "iê", "iêu", "iu", "oa", "oă", "oai", "oay", "oe", "oi", "ôi", "ơi", "ua",
    "uâ", "uây", "uê", "ui", "uô", "uôi", "uơ", "uy", "uya", "uyê", "uyu", "ưa", "ưi", "ươ", "ươi",
    "ươu", "ưu", "yê", "yêu",
];
const CODAS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
const TONES: &[&str] = &["", "s", "f", "r", "x", "j"];
const VOWELS: &[(char, &str)] = &[
    ('a', "áàảãạ"),
    ('ă', "ắằẳẵặ"),
    ('â', "ấầẩẫậ"),
    ('e', "éèẻẽẹ"),
    ('ê', "ếềểễệ"),
    ('i', "íìỉĩị"),
    ('o', "óòỏõọ"),
    ('ô', "ốồổỗộ"),
    ('ơ', "ớờởỡợ"),
    ('u', "úùủũụ"),
    ('ư', "ứừửữự"),
    ('y', "ýỳỷỹỵ"),
];

/// Bỏ dấu thanh, giữ mũ và móc.
fn plain(c: char) -> (char, usize) {
    for (base, toned) in VOWELS {
        if let Some(i) = toned.chars().position(|t| t == c) {
            return (*base, i + 1);
        }
    }
    (c, 0)
}

fn letter_keys(c: char) -> (char, &'static str) {
    match c {
        'ă' => ('a', "w"),
        'â' => ('a', "a"),
        'ê' => ('e', "e"),
        'ô' => ('o', "o"),
        'ơ' => ('o', "w"),
        'ư' => ('u', "w"),
        'đ' => ('d', "d"),
        other => (other, ""),
    }
}

fn keys(text: &[char]) -> String {
    let mut out = String::new();
    let mut tone = 0;
    for &c in text {
        let (base, t) = plain(c);
        let (letter, mark) = letter_keys(base);
        out.push(letter);
        out.push_str(mark);
        tone = tone.max(t);
    }
    out + TONES[tone]
}

struct Typist {
    eng: EnViEngine,
    focus: FocusContext,
    seq: u64,
    screen: Vec<char>,
}

impl Typist {
    fn new() -> Self {
        Self::with(LayoutConfig::default())
    }

    fn with(config: LayoutConfig) -> Self {
        Self {
            eng: EnViEngine::new(config),
            focus: FocusContext {
                focus_epoch: 1,
                commit_mode: CommitMode::LegacyInject,
                ..FocusContext::default()
            },
            seq: 0,
            screen: Vec::new(),
        }
    }

    /// '<' là Backspace.
    fn press(&mut self, ch: char) {
        self.seq += 1;
        let ev = InputEvent {
            epoch: EpochToken::new(1, self.seq),
            timestamp_ms: self.seq * 150,
            rtt_ms: 2,
            scan_code: 0,
            virtual_key: 0,
            key: match ch {
                ' ' => KeyCode::Space,
                '<' => KeyCode::Backspace,
                c => KeyCode::Char(c),
            },
            modifiers: KeyModifiers::default(),
            is_synthetic: false,
        };
        match self.eng.process_event(&self.focus, &ev) {
            ImeAction::PassThrough if ch == '<' => {
                self.screen.pop();
            }
            ImeAction::PassThrough => self.screen.push(ch),
            ImeAction::LegacyReplace {
                backspaces, text, ..
            } => {
                self.screen
                    .truncate(self.screen.len().saturating_sub(backspaces));
                self.screen.extend(text.chars());
            }
            _ => {}
        }
    }

    fn type_all(&mut self, keys: &str) {
        keys.chars().for_each(|c| self.press(c));
    }

    fn text(&self) -> String {
        self.screen.iter().collect()
    }
}

fn typed(keys: &str) -> String {
    let mut typist = Typist::new();
    typist.type_all(keys);
    typist.text()
}

/// Phím cần gõ thêm để chữ còn lại trên màn hình thành `target`; `None` nếu người dùng phải xóa tiếp.
fn keys_to_reach(left: &[char], target: &[char]) -> Option<String> {
    if left.len() > target.len() {
        return None;
    }
    let mut mark = "";
    let mut left_tone = 0;
    for (i, (&l, &t)) in left.iter().zip(target).enumerate() {
        let ((l, lt), (t, _)) = (plain(l), plain(t));
        left_tone = left_tone.max(lt);
        if l != t {
            let (letter, m) = letter_keys(t);
            // Chữ cuối còn thiếu mũ / móc thì gõ thêm ngay.
            if i + 1 != left.len() || l != letter {
                return None;
            }
            mark = m;
        }
    }
    let tone = target.iter().map(|&c| plain(c).1).max().unwrap_or(0);
    if left_tone != 0 && tone == 0 {
        return None;
    }
    let rest: Vec<char> = target[left.len()..].iter().map(|&c| plain(c).0).collect();
    let tone_key = if tone == left_tone { "" } else { TONES[tone] };
    Some(format!("{mark}{}{tone_key}", keys(&rest)))
}

/// Dựng một lần cho mọi ca: chạy bản debug tốn hàng chục giây.
fn syllables() -> &'static [String] {
    static ALL: OnceLock<Vec<String>> = OnceLock::new();
    ALL.get_or_init(build_syllables)
}

fn build_syllables() -> Vec<String> {
    let mut all = Vec::new();
    for onset in ONSETS {
        for nucleus in NUCLEI {
            for coda in CODAS {
                for tone in TONES {
                    let base: Vec<char> = format!("{onset}{nucleus}{coda}").chars().collect();
                    let word = typed(&format!("{}{tone} ", keys(&base)));
                    let word = word.trim_end();
                    let bare: String = word.chars().map(|c| plain(c).0).collect();
                    if bare == base.iter().collect::<String>() && is_valid_vietnamese_syllable(word)
                    {
                        all.push(word.to_owned());
                    }
                }
            }
        }
    }
    all.sort();
    all.dedup();
    all
}

/// Quét đủ mất vài phút: `ENVI_QUET_DU=1 cargo test --release -p core-ime --test delete_retype_tests`.
fn stride() -> usize {
    if std::env::var_os("ENVI_QUET_DU").is_some() {
        1
    } else {
        211
    }
}

fn report(name: &str, runs: u64, bad: &BTreeMap<String, String>) {
    for b in bad.values().step_by((bad.len() / 45).max(1)) {
        println!("{b}");
    }
    assert!(
        bad.is_empty(),
        "{name}: {} kiểu sai / {runs} lượt",
        bad.len()
    );
}

#[test]
fn tone_returns_to_its_place_after_deleting_a_typo() {
    for (line, want) in [
        ("laosp<", "láo"),
        ("baixe<", "bãi"),
        ("chuifh<", "chùi"),
        ("thaongr<<", "thảo"),
        ("laosp <<", "láo"),
        ("thuwownn <gr ", "thưởng "),
        ("hueenn <hj ", "huệnh "),
        // Dấu đang ở đúng chỗ thì xóa chỉ mất đúng một chữ.
        ("tieengs<<", "tiế"),
        ("huyeenf<", "huyề"),
    ] {
        assert_eq!(typed(line), want, "{line}");
    }
}

#[test]
fn a_typo_can_be_deleted_and_the_word_finished() {
    // Âm tiết Việt mà phím ròng trùng đúng một từ tiếng Anh ưu tiên (`EXACT_EN_PRIORITY`): chủ ý
    // giữ tiếng Anh (`core`), nên không đòi ra tiếng Việt (`coẻ`). Quét đủ 25/12/2026 mới thấy ca này.
    const ENGLISH_FIRST: [&str; 1] = ["coẻ"];
    let words: Vec<Vec<char>> = syllables()
        .iter()
        .filter(|w| !ENGLISH_FIRST.contains(&w.as_str()))
        .map(|w| w.chars().collect())
        .collect();
    let typos: Vec<char> = "abcdefghijklmnopqrstuvwxyz".chars().collect();
    let (mut runs, mut bad) = (0u64, BTreeMap::new());
    for (wi, word) in words.iter().enumerate().step_by(stride()) {
        let all = keys(word);
        for cut in 1..=all.len() {
            for extra in 0..3usize {
                let typo = typos[(wi * 7 + cut * 5 + extra * 11) % typos.len()];
                let second = typos[(wi * 3 + cut) % typos.len()];
                let mut wrong = format!("{}{typo}", &all[..cut]);
                if extra == 2 {
                    wrong.push(second);
                }
                if extra == 1 {
                    wrong.push(' ');
                }
                let mut t = Typist::new();
                t.type_all(&wrong);
                let shown = t.text();
                let mut line = wrong.clone();
                let more = loop {
                    if let Some(more) =
                        keys_to_reach(&t.screen, word).filter(|_| !t.screen.contains(&' '))
                    {
                        break more;
                    }
                    t.press('<');
                    line.push('<');
                };
                let left = t.text();
                t.type_all(&more);
                t.press(' ');
                line.push_str(&more);
                runs += 1;
                let (got, want) = (t.text(), word.iter().collect::<String>());
                if got.trim_end() != want {
                    bad.entry(format!("{left}+{more}")).or_insert(format!(
                        "{line:?} hiện {shown:?}, còn {left:?}, ra {got:?}, cần {want:?}"
                    ));
                }
            }
        }
    }
    report("gõ nhầm", runs, &bad);
}

#[test]
fn any_word_can_be_deleted_and_retyped_into_any_other() {
    let words: Vec<Vec<char>> = syllables().iter().map(|w| w.chars().collect()).collect();
    assert!(words.len() > 4000, "{}", words.len());
    let mut by_first: BTreeMap<char, Vec<usize>> = BTreeMap::new();
    for (i, w) in words.iter().enumerate() {
        by_first
            .entry(letter_keys(plain(w[0]).0).0)
            .or_default()
            .push(i);
    }
    let (mut runs, mut bad) = (0u64, BTreeMap::new());
    for (wi, word) in words.iter().enumerate().step_by(stride()) {
        for start in [keys(word), format!("{} <", keys(word))] {
            for deleted in 1..word.len() {
                let line = format!("{start}{}", "<".repeat(deleted));
                let left: Vec<char> = typed(&line).chars().collect();
                let Some(targets) = by_first.get(&letter_keys(plain(left[0]).0).0) else {
                    continue;
                };
                let fits: Vec<(usize, String)> = targets
                    .iter()
                    .filter_map(|&t| keys_to_reach(&left, &words[t]).map(|k| (t, k)))
                    .collect();
                let step = (fits.len() / 4).max(1);
                for (t, more) in fits.iter().skip(wi % step).step_by(step) {
                    runs += 1;
                    let got = typed(&format!("{line}{more} "));
                    let want: String = words[*t].iter().collect();
                    if got.trim_end() != want {
                        let left: String = left.iter().collect();
                        bad.entry(format!("{left}+{more}")).or_insert(format!(
                            "{line:?} còn {left:?}, gõ {more:?} ra {got:?}, cần {want:?}"
                        ));
                    }
                }
            }
        }
    }
    report("đổi sang từ khác", runs, &bad);
}

/// Bấm chuột, phím mũi tên, đổi cửa sổ: bộ lõi quên hết (`quen_ngu_canh`), rồi được đọc lại chữ trước con trỏ.
fn after_losing_context(on_screen: &str, keys: &str) -> String {
    let mut typist = Typist::new();
    typist.screen = on_screen.chars().collect();
    typist.eng.reset_word();
    typist.eng.recall_text_before_caret(on_screen);
    typist.type_all(keys);
    typist.text()
}

#[test]
fn deleting_into_an_old_word_after_a_click_keeps_vietnamese() {
    for (screen, keys, want) in [
        ("em đi việt", "<tj", "em đi việt"),
        ("việt", "<<eetj", "việt"),
        ("tiêng", "<<ngs", "tiếng"),
        ("chào anh ", "<<<<<s", "cháo"),
        ("anh gõ chữ, ", "<<<uwx", "anh gõ chữ"),
        ("dòng một\nhai", "<if", "dòng một\nhài"),
        ("xong 😀 thê", "<ees", "xong 😀 thế"),
        // Gõ dính ngay sau từ cũ mà không xóa: từ cũ không được đổi.
        ("hoa", "s", "hoas"),
        ("việt", "x<<tj", "việt"),
        ("thu", " as<as", "thu á"),
        ("off", "<fice ", "office "),
        ("hello wor", "<rld ", "hello world "),
    ] {
        assert_eq!(
            after_losing_context(screen, keys),
            want,
            "{screen:?} + {keys:?}"
        );
    }
}

#[test]
fn every_syllable_survives_click_delete_and_retype() {
    let mut wrong = Vec::new();
    for word in syllables() {
        let chars: Vec<char> = word.chars().collect();
        for cut in 1..=chars.len().min(3) {
            let left = &chars[..chars.len() - cut];
            let Some(rest) = keys_to_reach(left, &chars) else {
                continue;
            };
            // Vài vần hiếm ("buơ") gõ thẳng cũng không ra: không phải lỗi của việc xóa.
            if typed(&format!("{}{rest}", keys(left))) != *word {
                continue;
            }
            let got = after_losing_context(word, &format!("{}{rest}", "<".repeat(cut)));
            if got != *word {
                wrong.push(format!("{word} -{cut} +{rest} = {got}"));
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

/// Dấu còn sẵn mà gõ lại phím dấu theo thói quen thì giữ dấu; bấm thêm lần nữa mới là bỏ dấu.
#[test]
fn retyping_the_tail_out_of_habit_keeps_the_tone() {
    for (keys, want) in [
        ("vieetj<tj ", "việt "),
        ("vieejt<tj ", "việt "),
        ("vieetj <<tj ", "việt "),
        ("vietej<tej ", "việt "),
        ("dduowngf<<ngf ", "đường "),
        ("duongwfd<<ngwfd", "đường"),
        ("tieengs<<ngs ", "tiếng "),
        ("hoaf<f", "hò"),
        ("vieetj<tjj", "viêtj"),
        // Không xóa thì hai lần phím dấu vẫn là bỏ dấu như cũ.
        ("vieetjj", "viêtj"),
        ("ass", "as"),
    ] {
        assert_eq!(typed(keys), want, "{keys}");
    }
}

/// Hồi quy 26/12/2026: chuyển sang cửa sổ khác, bấm vào sau một từ cũ rồi xóa lùi và gõ dấu. Kỷ nguyên
/// tiêu điểm đã đổi nên phím kế tiếp xóa luôn từ vừa đọc được trước con trỏ, sửa dấu không ăn.
#[test]
fn recall_right_after_a_focus_change_is_not_wiped() {
    let mut eng = EnViEngine::new(LayoutConfig::default());
    let mut focus = FocusContext {
        focus_epoch: 1,
        app_id: "notepad.exe".to_owned(),
        commit_mode: CommitMode::LegacyInject,
        ..FocusContext::default()
    };
    let press = |eng: &mut EnViEngine, focus: &FocusContext, seq: u64, key: KeyCode| {
        eng.process_event(
            focus,
            &InputEvent {
                epoch: EpochToken::new(focus.focus_epoch, seq),
                timestamp_ms: seq * 100,
                rtt_ms: 1,
                scan_code: 0,
                virtual_key: 0,
                key,
                modifiers: KeyModifiers::default(),
                is_synthetic: false,
            },
        )
    };
    let _ = press(&mut eng, &focus, 1, KeyCode::Char('a'));
    focus.focus_epoch = 2;
    eng.reset_word();
    eng.recall_text_before_caret("toan ");
    let _ = press(&mut eng, &focus, 2, KeyCode::Backspace);
    let toned = press(&mut eng, &focus, 3, KeyCode::Char('s'));
    assert!(
        matches!(toned, ImeAction::LegacyReplace { backspaces: 2, ref text, .. } if text == "án"),
        "{toned:?}"
    );
}
