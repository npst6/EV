// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Gõ nhanh: dấu cách bấm sớm / trễ một nhịp hoặc hụt hẳn làm hai từ dính nhau, mất dấu.

use super::*;

/// Hai phím lật thứ tự khi ngón này chưa nhấc ngón kia đã xuống: cách nhau chưa tới chừng này.
const ROLLOVER_MS: u64 = 60;

/// Nhịp quanh dấu cách gần nhất, chỉ có thời gian, không có chữ.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Pace {
    last_ms: u64,
    before_space: Option<u64>,
    after_space: Option<u64>,
}

impl Pace {
    /// Gọi sau khi xử lý phím. `starts_word`: phím này là chữ đầu của từ.
    pub(super) fn tick(&mut self, key: KeyCode, now: u64, starts_word: bool) {
        let gap = now.saturating_sub(self.last_ms);
        self.last_ms = now;
        match key {
            KeyCode::Space => (self.before_space, self.after_space) = (Some(gap), None),
            KeyCode::Char(_) if starts_word => self.after_space = self.before_space.and(Some(gap)),
            KeyCode::Char(_) => {}
            _ => (self.before_space, self.after_space) = (None, None),
        }
    }

    fn rolled(gap: Option<u64>) -> bool {
        gap.is_some_and(|ms| ms <= ROLLOVER_MS)
    }
}

/// Từ khoa học viết liền theo sách giáo khoa, dù cắt đôi vẫn ra hai âm tiết đúng.
const LOANWORDS: [&str; 12] = [
    "nitơ", "hiđrô", "magiê", "hêli", "mêtan", "êtan", "prôpan", "butan", "axêtôn", "vitamin",
    "mangan", "titan",
];

/// Đầu từ tiếng Anh trùng "phím dấu + từ Việt": "frown" không phải "f" + "rơn".
const ENGLISH_ONSETS: [&str; 10] = ["fr", "fl", "st", "sp", "sl", "sm", "sn", "sk", "sw", "sc"];

/// Đuôi từ tiếng Anh trùng âm tiết Việt: "keenly", "godown", "seeded".
const ENGLISH_TAILS: [&str; 24] = [
    "a", "an", "be", "de", "don", "dom", "down", "dy", "e", "ho", "i", "in", "le", "ly", "man",
    "me", "mon", "ne", "o", "on", "son", "te", "ty", "y",
];

impl EnViEngine {
    /// Chữ đang hiện và chữ nên thay, tính cả từ đứng trước nếu dấu cách lật chỗ với phím bên cạnh.
    /// Trả về `(từ trước mới, từ này mới)`; từ trước là `None` khi chỉ hụt dấu cách trong từ này.
    pub(super) fn untangle_rush(&self) -> Option<(Option<WordSnapshot>, String)> {
        if !self.config.auto_correct || self.config.macros_only || !self.raw_ascii.is_ascii() {
            return None;
        }
        self.unroll_space().or_else(|| {
            let (first, second) = self.split_glued()?;
            Some((None, format!("{first} {second}")))
        })
    }

    /// "vieet jnam", "anhy eeu", "an hyeeu": chuyển đúng một phím qua dấu cách thì cả hai từ thành đúng.
    fn unroll_space(&self) -> Option<(Option<WordSnapshot>, String)> {
        let previous = self.committed.last().filter(|w| !w.rendered.is_empty())?;
        if previous.unfinished.is_some() || !previous.raw_ascii.is_ascii() {
            return None;
        }
        let current = unhorn_open_uo(self.rendered.clone());
        let fine = is_syllable(&previous.rendered) && is_syllable(&current);
        if fine || is_known_word(&self.raw_ascii) {
            return None;
        }
        let (before, now) = (previous.raw_ascii.as_str(), self.raw_ascii.as_str());
        let both_broken = !is_syllable(&previous.rendered) && !is_syllable(&current);
        let repair = |keys: String, rest: String| {
            let next = if rest.is_empty() {
                rest
            } else {
                self.compose(&rest)?
            };
            Some((self.compose(&keys)?, keys, next))
        };
        let method = self.config.method;
        let now_lower = now.to_ascii_lowercase();
        let early = Pace::rolled(self.pace.after_space)
            .then(|| {
                let (key, rest) = now.split_at(1);
                repair(format!("{before}{key}"), rest.to_owned())
            })
            .flatten()
            .filter(|(_, _, next)| {
                // Từ trước đã có dấu mà nhận thêm phím dấu là đổi dấu của người dùng ("thấy frown").
                let retones =
                    is_toned(&previous.rendered) && now_lower.starts_with(tone_keys_for(method));
                if retones {
                    return false;
                }
                let english = ENGLISH_ONSETS
                    .iter()
                    .any(|onset| now_lower.starts_with(onset));
                both_broken
                    || (!english
                        && (is_marked(next)
                            || is_stray_tone(method, &previous.rendered, &now_lower)))
            });
        let late = || {
            if !Pace::rolled(self.pace.before_space) || is_known_word(before) {
                return None;
            }
            let (rest, key) = before.split_at(before.len().saturating_sub(1));
            repair(rest.to_owned(), format!("{key}{now}"))
                .filter(|(word, _, next)| both_broken || is_marked(word) || is_marked(next))
        };
        let (word, keys, next) = early.or_else(late)?;
        let fixed = WordSnapshot {
            raw_ascii: keys,
            rendered: word,
            reverted_raw: false,
            unfinished: None,
        };
        Some((Some(fixed), next))
    }

    /// "anhyeeu" → "anh yêu". Chỉ khi dòng đang là tiếng Việt, có gõ dấu, và chỉ có một cách tách.
    fn split_glued(&self) -> Option<(String, String)> {
        let raw = self.raw_ascii.as_str();
        // Hai âm tiết tiếng Việt ghép dính tối đa ~16 phím; chặn chuỗi dài (URL, mã đơn, token)
        // để không sinh hàng trăm `EnViEngine` tạm gây khựng luồng bắt phím hệ điều hành.
        let plain_word = (4..=16).contains(&raw.len())
            && raw.chars().all(|c| c.is_ascii_alphanumeric())
            && !raw.chars().skip(1).any(|c| c.is_ascii_uppercase());
        let current = unhorn_open_uo(self.rendered.clone());
        if !plain_word || !self.line_has_vietnamese() || is_syllable(&current) || is_known_word(raw)
        {
            return None;
        }
        let mut ways = Vec::new();
        for i in 2..raw.len().saturating_sub(1) {
            let (a, b) = raw.split_at(i);
            let Some((first, second)) = self.compose(a).zip(self.compose(b)) else {
                continue;
            };
            // Một chữ lẻ thường là đuôi của từ đang dở ("đư|ợ", "vi|ê"), không phải từ riêng.
            if second.chars().count() < 2 {
                continue;
            }
            let whole = format!("{first}{second}").to_lowercase();
            if LOANWORDS.contains(&whole.as_str()) {
                return None;
            }
            // Cặp hay đi liền ("xin chào") là bằng chứng đủ mạnh, chỉ có dấu thanh cũng tách.
            let pair = format!("{} {}", syllable_key(&first), syllable_key(&second));
            if crate::vn_dict_generated::is_common_pair(&pair) {
                return Some((first, second));
            }
            let method = self.config.method;
            let honest =
                |word: &str, keys: &str| !is_marked(word) || marks_are_typed_together(method, keys);
            if honest(&first, a) && honest(&second, b) && !ENGLISH_TAILS.contains(&b) {
                ways.push((first, second));
            }
        }
        let only = ways.pop().filter(|_| ways.is_empty())?;
        (is_marked(&only.0) || is_marked(&only.1)).then_some(only)
    }

    /// Thay chữ trên màn hình bằng bản đã gỡ, kèm dấu vừa bấm, và nhớ lại từng từ để còn xóa lùi được.
    pub(super) fn replace_untangled(
        &mut self,
        event: &InputEvent,
        previous: Option<WordSnapshot>,
        text: &str,
    ) -> ImeAction {
        let separator = match event.key {
            KeyCode::Char(c) => c,
            _ => ' ',
        };
        let mut shown = self.rendered.clone();
        let mut wanted = text.to_owned();
        if let Some(fixed) = &previous {
            if let Some(old) = self.committed.pop() {
                shown = format!("{} {shown}", old.rendered);
            }
            wanted = format!("{} {text}", fixed.rendered).trim_end().to_owned();
        }
        self.clear_active_word();
        for word in previous
            .into_iter()
            .map(|w| w.rendered.clone())
            .chain(text.split(' ').map(str::to_owned))
        {
            if !word.is_empty() {
                self.remember(WordSnapshot {
                    raw_ascii: keys_for(&word, self.config.method),
                    rendered: word,
                    reverted_raw: false,
                    unfinished: None,
                });
            }
        }
        wanted.push(separator);
        self.emit_legacy_replace_text(event, &shown, wanted)
    }

    /// Gõ thử chuỗi phím trên bộ lõi trắng; `None` nếu không ra một âm tiết tiếng Việt.
    fn compose(&self, keys: &str) -> Option<String> {
        let mut scratch = Self::new(LayoutConfig {
            auto_capitalize: false,
            ..self.config.clone()
        });
        let focus = FocusContext {
            commit_mode: CommitMode::LegacyInject,
            ..FocusContext::default()
        };
        for (i, c) in keys.chars().enumerate() {
            let event = InputEvent {
                epoch: EpochToken::new(focus.focus_epoch, i as u64 + 1),
                timestamp_ms: 0,
                rtt_ms: 0,
                scan_code: 0,
                virtual_key: 0,
                key: KeyCode::Char(c),
                modifiers: Default::default(),
                is_synthetic: false,
            };
            let _ = scratch.handle_char(&focus, &event, c);
        }
        let word = unhorn_open_uo(std::mem::take(&mut scratch.rendered));
        (!scratch.reverted_raw && is_syllable(&word)).then_some(word)
    }
}

/// Có mũ, móc hoặc đ: người gõ phải bấm hai phím nên gần như chắc là tiếng Việt. Chỉ có dấu thanh thì
/// chưa đủ: "server" cũng thành "sẻ vẻ", "canvas" thành "can vá".
fn is_marked(word: &str) -> bool {
    bare(word).chars().any(|c| "ăâđêôơư".contains(c))
}

fn tone_keys_for(method: InputMethod) -> &'static [char] {
    match method {
        InputMethod::Telex => &['s', 'f', 'r', 'x', 'j'],
        InputMethod::Vni => &['1', '2', '3', '4', '5'],
        InputMethod::Viqr => &['\'', '`', '?', '~', '.'],
    }
}

fn is_toned(word: &str) -> bool {
    word.chars()
        .any(|c| matches!(decompose_vowel(c), Some((_, tone, _)) if tone != Tone::None))
}

/// Mũ, móc, đ phải gõ liền hai phím theo đúng kiểu gõ đang bật (`Telex`/`VNI`/`VIQR`).
fn marks_are_typed_together(method: InputMethod, keys: &str) -> bool {
    let lower = keys.to_ascii_lowercase();
    match method {
        InputMethod::Telex => ["aa", "ee", "oo", "aw", "ow", "uw", "dd"]
            .iter()
            .any(|pair| lower.contains(pair)),
        InputMethod::Vni => lower.chars().any(|c| matches!(c, '6' | '7' | '8' | '9')),
        InputMethod::Viqr => {
            lower.contains("dd") || lower.chars().any(|c| matches!(c, '^' | '+' | '('))
        }
    }
}

/// Phím dấu rơi sang đầu từ sau: "viêt jnam". Các cặp hay mở đầu từ tiếng Anh thì không tính.
fn is_stray_tone(method: InputMethod, previous: &str, now_lower: &str) -> bool {
    let mut keys = now_lower.chars();
    let (key, next) = (keys.next(), keys.next());
    let odd_pair = method == InputMethod::Telex
        && next.is_some_and(|n| !is_vietnamese_vowel(n))
        && match key {
            Some('j' | 'r' | 'x') => true,
            Some('s') => next.is_some_and(|n| !"chklmnpqtw".contains(n)),
            Some('f') => next.is_some_and(|n| !"lr".contains(n)),
            _ => false,
        };
    odd_pair || (now_lower.starts_with(tone_keys_for(method)) && is_marked(previous))
}

/// Chữ không dấu thanh + số thanh, để "hòa" và "hoà" là một. Phải khớp `pair_key` trong sync-dictionaries.py.
fn syllable_key(word: &str) -> String {
    let tone = word.chars().find_map(|c| match decompose_vowel(c)?.1 {
        Tone::None => None,
        Tone::Acute => Some('1'),
        Tone::Grave => Some('2'),
        Tone::Hook => Some('3'),
        Tone::Tilde => Some('4'),
        Tone::Dot => Some('5'),
    });
    let mut key = bare(word);
    key.push(tone.unwrap_or('0'));
    key
}

/// Chữ thường, bỏ dấu thanh, giữ mũ, móc và đ.
fn bare(word: &str) -> String {
    vn_to_lower(word)
        .chars()
        .map(|c| {
            decompose_vowel(c).map_or(c, |(base, _, _)| compose_vowel(base, Tone::None, false))
        })
        .collect()
}

fn is_known_word(raw: &str) -> bool {
    crate::en_dict_generated::is_common_english_exception(raw)
}

/// Âm tiết viết được: vần tắc (c, ch, p, t) bắt buộc có dấu sắc hoặc nặng.
fn is_syllable(word: &str) -> bool {
    let lower = vn_to_lower(word);
    let stopped = lower.ends_with(['c', 'p', 't']) || lower.ends_with("ch");
    let toned = lower
        .chars()
        .any(|c| matches!(decompose_vowel(c), Some((_, Tone::Acute | Tone::Dot, _))));
    // "yê" chỉ đứng đầu từ hoặc sau "u": không có "hyêu".
    let letters: Vec<char> = bare(word).chars().collect();
    let odd_y = letters
        .windows(3)
        .any(|w| w[0] != 'u' && w[1] == 'y' && w[2] == 'ê');
    // Vần "iê" không có âm đầu thì viết "yê".
    let odd_i = letters.starts_with(&['i', 'ê']);
    !odd_y
        && !odd_i
        // "ươ" luôn có chữ theo sau ("người"), "uơ" luôn có âm đầu ("thuở").
        && !letters.ends_with(&['ư', 'ơ'])
        && letters != ['u', 'ơ']
        && lower.chars().any(is_vietnamese_vowel)
        && (!stopped || toned)
        && is_valid_vietnamese_syllable(word)
}
