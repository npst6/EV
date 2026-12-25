// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Người gõ giả: gõ cả tin nhắn, lỡ tay, xóa, gõ tiếp. Chữ cuối cùng phải đúng câu định gõ.

#![forbid(unsafe_code)]

use core_ime::EnViEngine;
use ime_protocol::*;
use std::collections::BTreeMap;

const MESSAGES: &[&str] = &[
    "chào anh, em gửi lại báo giá hôm qua nhé",
    "Tùng ơi, chiều nay mấy giờ họp? Để tôi báo mọi người",
    "không được đâu, phải sửa lại cái này trước đã",
    "Thưởng Tết năm nay có nhiều hơn năm ngoái không",
    "gõ xong xóa rồi gõ tiếp vẫn phải ra đúng chữ",
    "email này gửi cho khách, file ở trong Drive nhé",
    "ok để mình xem lại deadline rồi trả lời sau",
    "Nguyễn Huệ, Lý Thường Kiệt, Đà Nẵng, Thừa Thiên",
    "chuyện nhỏ thôi mà, đừng nghĩ ngợi nhiều quá",
    "HÀ NỘI mùa này vắng những cơn mưa",
    "khuya rồi, ngủ đi. Mai còn dậy sớm đưa con đi học",
    "giá xuống nữa thì mua, còn không thì thôi",
    "quyển sách ấy ở trên kệ, cạnh cái quạt",
    "hòa bình, thuở xưa, quờ quạng, ngoằn ngoèo, khuỷu tay",
    "review lại code, fix bug, rồi push lên server",
];
const SLIPS: &[char] = &[
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', ' ', ',', '.', '1', '6',
];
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

fn plain(c: char) -> (char, usize) {
    let upper = c.is_uppercase();
    let low = c.to_lowercase().next().unwrap_or(c);
    for (base, toned) in VOWELS {
        if let Some(i) = toned.chars().position(|t| t == low) {
            let b = if upper {
                base.to_uppercase().next().unwrap_or(*base)
            } else {
                *base
            };
            return (b, i + 1);
        }
    }
    (c, 0)
}

/// Phím chữ và phím mũ / móc.
fn letter(c: char, vni: bool) -> (char, Option<char>) {
    let low = c.to_lowercase().next().unwrap_or(c);
    let (base, telex, digit) = match low {
        'ă' => ('a', 'w', '8'),
        'â' => ('a', 'a', '6'),
        'ê' => ('e', 'e', '6'),
        'ô' => ('o', 'o', '6'),
        'ơ' => ('o', 'w', '7'),
        'ư' => ('u', 'w', '7'),
        'đ' => ('d', 'd', '9'),
        _ => return (c, None),
    };
    let base = if c.is_uppercase() {
        base.to_ascii_uppercase()
    } else {
        base
    };
    (base, Some(if vni { digit } else { telex }))
}

fn tone_key(tone: usize, vni: bool) -> Option<char> {
    (tone > 0).then(|| if vni { "12345".as_bytes()[tone - 1] } else { b"sfrxj"[tone - 1] } as char)
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

struct Typist {
    eng: EnViEngine,
    focus: FocusContext,
    seq: u64,
    screen: Vec<char>,
    log: String,
}

impl Typist {
    fn new(config: LayoutConfig) -> Self {
        Self {
            eng: EnViEngine::new(config),
            focus: FocusContext {
                focus_epoch: 1,
                commit_mode: CommitMode::LegacyInject,
                ..FocusContext::default()
            },
            seq: 0,
            screen: Vec::new(),
            log: String::new(),
        }
    }

    fn press(&mut self, ch: char) {
        self.seq += 1;
        self.log.push(ch);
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
}

/// Phím kế tiếp để màn hình tiến tới câu đích, hoặc `None` nếu phải xóa bớt.
/// `habit`: vừa xóa xong, người dùng gõ lại nguyên đuôi phím quen tay ("việ" + "tj"), không để ý dấu
/// còn sẵn trên màn hình (25/12: "gõ xong xóa xong gõ tiếp vẫn lỗi").
fn next_keys(screen: &[char], goal: &[char], vni: bool, habit: bool) -> Option<Vec<char>> {
    if screen.len() > goal.len() {
        return None;
    }
    let start = goal[..screen.len()]
        .iter()
        .rposition(|c| !c.is_alphabetic())
        .map_or(0, |i| i + 1);
    if screen[..start] != goal[..start] {
        return None;
    }
    let end = goal[start..]
        .iter()
        .position(|c| !c.is_alphabetic())
        .map_or(goal.len(), |i| start + i);
    let (seen, word) = (&screen[start..], &goal[start..end]);
    let mut out = Vec::new();
    let mut seen_tone = 0;
    for (i, (&s, &w)) in seen.iter().zip(word).enumerate() {
        let ((s, st), (w, _)) = (plain(s), plain(w));
        seen_tone = seen_tone.max(st);
        if s != w {
            let (base, mark) = letter(w, vni);
            if s != base || i + 1 != seen.len() {
                return None;
            }
            out.extend(mark);
        }
    }
    let tone = word.iter().map(|&c| plain(c).1).max().unwrap_or(0);
    if seen_tone != 0 && tone == 0 {
        return None;
    }
    for &c in &word[seen.len()..] {
        let (base, mark) = letter(plain(c).0, vni);
        out.push(base);
        out.extend(mark);
    }
    let retypes = habit && seen.len() < word.len();
    if retypes {
        out.extend(seen.last().and_then(|&c| letter(plain(c).0, vni).1));
    }
    if tone != seen_tone || retypes {
        out.extend(tone_key(tone, vni));
    }
    // Hết từ thì gõ luôn dấu cách / dấu câu đứng sau.
    out.extend(goal[end..].iter().take_while(|c| !c.is_alphabetic()));
    Some(out)
}

fn write_message(
    goal: &str,
    config: LayoutConfig,
    slips: usize,
    rng: &mut Rng,
) -> Result<(), String> {
    let vni = config.method == InputMethod::Vni;
    let goal: Vec<char> = goal.chars().collect();
    let mut t = Typist::new(config);
    for _ in 0..4000 {
        let habit = slips > 0 && t.log.ends_with('<') && rng.below(2) == 0;
        let Some(plan) = next_keys(&t.screen, &goal, vni, habit) else {
            if t.screen.is_empty() {
                break;
            }
            t.press('<');
            continue;
        };
        if plan.is_empty() {
            break;
        }
        let slip = slips > 0 && rng.below(100) < slips;
        if slip {
            let cut = rng.below(plan.len() + 1);
            plan[..cut].iter().for_each(|&c| t.press(c));
            for _ in 0..=rng.below(3) {
                t.press(SLIPS[rng.below(SLIPS.len())]);
            }
            // Đôi khi xóa quá tay, có khi quay lại hẳn mấy từ trước.
            for _ in 0..[0, 0, 1, 2, 4, 9][rng.below(6)] {
                if !t.screen.is_empty() {
                    t.press('<');
                }
            }
        } else {
            let before = t.log.len();
            let shown: String = t.screen.iter().collect();
            plan.iter().for_each(|&c| t.press(c));
            let want = &goal[..t.screen.len().min(goal.len())];
            if t.screen != want {
                let tail: String = t.log[before.saturating_sub(24)..].to_string();
                let got: String = t
                    .screen
                    .iter()
                    .skip(shown.chars().count().saturating_sub(8))
                    .collect();
                let need: String = want
                    .iter()
                    .skip(shown.chars().count().saturating_sub(8))
                    .collect();
                return Err(format!("phím {tail:?}: ra {got:?}, cần {need:?}"));
            }
        }
    }
    if t.screen != goal {
        return Err(format!(
            "không tới đích: {}",
            t.screen.iter().collect::<String>()
        ));
    }
    Ok(())
}

#[test]
fn messages_come_out_right_no_matter_how_many_slips() {
    let rounds = if std::env::var_os("ENVI_QUET_DU").is_some() {
        20_000
    } else {
        25
    };
    let mut bad = BTreeMap::new();
    let mut runs = 0u64;
    for method in [InputMethod::Telex, InputMethod::Vni] {
        for tone_placement in [TonePlacement::Classic, TonePlacement::Modern] {
            for (mi, message) in MESSAGES.iter().enumerate() {
                for round in 0..rounds {
                    let config = LayoutConfig {
                        method,
                        tone_placement,
                        ..LayoutConfig::default()
                    };
                    // Kiểu đặt dấu khác nhau thì câu đích cũng khác.
                    let goal = match tone_placement {
                        TonePlacement::Modern => {
                            message.replace("xóa", "xoá").replace("hòa", "hoà")
                        }
                        TonePlacement::Classic => (*message).to_owned(),
                    };
                    let mut rng = Rng(((mi as u64 + 1) << 32 | (round as u64 + 1))
                        .wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    runs += 1;
                    let slips = if round == 0 { 0 } else { 30 };
                    if let Err(e) = write_message(&goal, config, slips, &mut rng) {
                        bad.entry(format!(
                            "{method:?} {tone_placement:?} {}",
                            e.chars().rev().take(24).collect::<String>()
                        ))
                        .or_insert(format!(
                            "{method:?}/{tone_placement:?}{} {e}",
                            if round == 0 { " (không lỡ tay)" } else { "" }
                        ));
                    }
                }
            }
        }
    }
    for b in bad.values().step_by((bad.len() / 70).max(1)) {
        println!("{b}");
    }
    assert!(bad.is_empty(), "{} kiểu sai / {runs} tin", bad.len());
}
