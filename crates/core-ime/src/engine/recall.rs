// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Xóa lùi và nhớ lại các từ đứng trước con trỏ.

use super::*;

/// Từ mượn bị trả về chữ thô ngay giữa chừng (`canx` = "cãn" rồi `i` → "canxi"): xóa chữ cuối chỉ
/// được mất đúng chữ đó, không dựng lại tiếng Việt.
const DELETES_LITERALLY: [&str; 6] = ["canxi", "natri", "urani", "mangan", "vonfram", "pascan"];

impl EnViEngine {
    /// Bấm chuột, mũi tên hay đổi cửa sổ xong thì bộ lõi không biết trước con trỏ có chữ gì, nên xóa
    /// một chữ rồi gõ dấu là ra "việtj" (25/12). Bên ngoài đọc ô nhập rồi đưa đoạn trước con trỏ vào đây.
    pub fn recall_text_before_caret(&mut self, text: &str) {
        let idle = self.rendered.is_empty() && self.committed.is_empty();
        if !idle || self.touching.is_some() || self.config.macros_only {
            return;
        }
        // Đọc ngay sau khi đổi cửa sổ: nhận kỷ nguyên tiêu điểm của phím kế tiếp (xem `recall_active_word`).
        self.state_epoch = 0;
        let line = text.rsplit(['\n', '\r']).next().unwrap_or("");
        // Dấu tổ hợp hay biểu tượng cảm xúc: một lần xóa không bằng một ký tự, chỉ tin phần phía sau.
        let countable = |c: char| {
            c <= '\u{2FFF}' && !matches!(c, '\u{0300}'..='\u{036F}' | '\u{200B}'..='\u{200F}')
        };
        let start = line
            .char_indices()
            .rev()
            .find(|(_, c)| !countable(*c))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let mut word = String::new();
        for ch in line[start..].chars() {
            if ch.is_alphanumeric() {
                word.push(ch);
                continue;
            }
            let seen = std::mem::take(&mut word);
            if seen.chars().count() > MAX_WORD_CHARS {
                self.forget_committed();
            } else {
                self.remember(WordSnapshot {
                    raw_ascii: keys_for(&seen, self.config.method),
                    rendered: seen,
                    reverted_raw: false,
                    unfinished: None,
                });
            }
        }
        if word.chars().count() > MAX_WORD_CHARS {
            self.forget_committed();
        } else if !word.is_empty() {
            self.touching = Some(word);
        }
    }

    /// Mở trực tiếp một từ cũ vào vùng soạn thảo (preedit) cho chế độ `Composition` (IBus/Linux)
    /// sau khi ứng dụng đã gỡ từ cũ bằng `delete_surrounding_text`.
    pub fn recall_active_word(&mut self, word: &str) {
        if word.is_empty()
            || word.chars().count() > MAX_WORD_CHARS
            || !word.chars().all(char::is_alphanumeric)
            || self.config.macros_only
        {
            return;
        }
        self.reset_word();
        // Ứng dụng gọi `reset` rồi mở lại từ ngay (IBus, 26/12/2026): kỷ nguyên tiêu điểm đã đổi mà bộ lõi
        // chưa thấy phím nào. Để 0 thì phím kế tiếp nhận kỷ nguyên mới, không xóa mất từ vừa mở lại.
        self.state_epoch = 0;
        self.raw_ascii = keys_for(word, self.config.method);
        self.rendered = word.to_owned();
        self.push_snapshot();
        self.retyped = Some(String::new());
    }

    /// Mở từ có sẵn ra sửa khi người dùng xóa vào nó, bỏ nó đi khi con trỏ đã qua chỗ khác.
    pub(super) fn settle_touching_word(&mut self, key: KeyCode) {
        if self.touching.is_none() {
            return;
        }
        let at_word = self.rendered.is_empty();
        match key {
            KeyCode::Backspace if at_word => {
                if let Some(word) = self.touching.take() {
                    self.raw_ascii = keys_for(&word, self.config.method);
                    self.rendered = word;
                    self.push_snapshot();
                }
            }
            KeyCode::Char(c) if c.is_alphanumeric() => {}
            KeyCode::Backspace => {}
            _ => {
                if !(at_word && is_recallable_separator(key)) {
                    self.touching = None;
                    self.forget_committed();
                }
            }
        }
    }

    pub(super) fn handle_backspace(
        &mut self,
        focus: &FocusContext,
        event: &InputEvent,
    ) -> ImeAction {
        if self.rendered.is_empty() {
            // Ở `Composition`/`SafeCommit`, từ cũ đã chốt thẳng vào ứng dụng; kéo lại vào preedit
            // sẽ làm nhân đôi chữ (`"xin "` + Backspace + `s` -> `"xinxín"`). Chỉ nhớ lại trong `LegacyInject`.
            if focus.commit_mode != CommitMode::LegacyInject {
                self.forget_committed();
                return ImeAction::PassThrough;
            }
            // Backspace này xóa một ký tự ngăn cách: nhớ lại từ đứng trước nó để sửa tiếp.
            if let Some(mut prev_word) = self.committed.pop().filter(|w| !w.rendered.is_empty()) {
                self.raw_ascii = std::mem::take(&mut prev_word.raw_ascii);
                self.rendered = std::mem::take(&mut prev_word.rendered);
                self.reverted_raw = prev_word.reverted_raw;
                self.resume = prev_word.unfinished.take().filter(|(composed, _)| {
                    self.rendered == self.raw_ascii
                        || unhorn_open_uo(composed.clone()) == self.rendered
                });
                // Dấu cách đã sửa chữ gõ thừa / đảo (`thuwownn` → "thươn"): gõ tiếp từ chữ đang thấy,
                // không quay lại chuỗi phím sai, nếu không cả từ thành chữ thô (25/12).
                if self.resume.is_none() && self.rendered != self.raw_ascii && !self.reverted_raw {
                    self.raw_ascii = keys_for(&self.rendered, self.config.method);
                }
                self.push_snapshot();
                self.retyped = (!self.reverted_raw).then(String::new);
            }
            return ImeAction::PassThrough;
        }

        self.resume = None;
        if focus.commit_mode == CommitMode::LegacyInject {
            // In LegacyInject (macOS CGEventTap / Windows hook), ALWAYS let the OS delete
            // exactly 1 trailing visible character natively via `PassThrough` (0 synthetic backspaces!).
            // Preserve ASCII `raw_ascii` from snapshot history when available so Smart Restore,
            // RevertRaw, and Macros keep working after pressing Backspace mid-word.
            // Phím vừa xóa chính là phím gõ nhầm làm cả từ bị trả về chữ thô: lấy lại chữ Việt
            // trước đó, nếu không từ này kẹt ở "tiếng Anh" tới hết (25/12).
            // Trừ vài từ mượn: ở đó người dùng chỉ muốn xóa một chữ.
            if let Some(before) = self.snapshot_before_auto_restore().filter(|_| {
                let seen = self.rendered.to_lowercase();
                // Đang xóa dở một từ trong danh sách (`vonfr`) cũng tính.
                seen.len() < 4 || !DELETES_LITERALLY.iter().any(|w| w.starts_with(&seen))
            }) {
                self.history.pop();
                let on_screen = std::mem::replace(&mut self.rendered, before.rendered.clone());
                self.raw_ascii = before.raw_ascii.clone();
                self.reverted_raw = false;
                self.retyped = Some(String::new());
                return self.emit_legacy_replace_text(event, &on_screen, before.rendered.clone());
            }
            let on_screen = self.rendered.clone();
            let _ = self.rendered.pop();
            if self.rendered.is_empty() {
                self.clear_active_word();
                return ImeAction::PassThrough;
            }
            // Bớt một chữ thì chỗ đặt dấu đổi theo: "laóp" còn "láo", không phải "laó" (25/12).
            let mut chars: Vec<char> = self.rendered.chars().collect();
            self.relocate_existing_tone(&mut chars);
            let settled: String = chars.into_iter().collect();
            let tone_moved = settled != self.rendered;
            self.rendered = settled;
            if let Some(pos) = self
                .history
                .iter()
                .rposition(|s| s.rendered == self.rendered)
            {
                // Giữ các mốc cũ hơn: gõ nhầm hai, ba phím vẫn lùi được về chữ Việt.
                self.history.truncate(pos + 1);
                if let Some(seen) = self.history.last() {
                    self.raw_ascii = seen.raw_ascii.clone();
                    self.reverted_raw = seen.reverted_raw;
                }
            } else {
                // Không có mốc nào đúng chữ đang hiện: suy chuỗi phím từ chính chữ đó. Trước đây
                // đoán theo độ dài nên phím kế tiếp mất dấu / dư chữ / nhảy tiếng Anh (25/12).
                self.raw_ascii = keys_for(&self.rendered, self.config.method);
                self.reverted_raw = self.reverted_raw && self.rendered.is_ascii();
                self.history.clear();
                self.push_snapshot();
            }
            // If user deleted the typo that triggered Smart Restore, unlock Vietnamese typing cleanly.
            if self.reverted_raw && !should_smart_restore(&self.raw_ascii, &self.rendered) {
                self.reverted_raw = false;
            }
            self.retyped = (!self.reverted_raw).then(String::new);
            if tone_moved {
                return self.emit_legacy_replace_text(event, &on_screen, self.rendered.clone());
            }
            return ImeAction::PassThrough;
        }

        // Composition mode: nếu từ được mở lại từ `recall_active_word` (chỉ có 1 mốc lịch sử mà dài > 1 ký tự),
        // chỉ xóa đúng 1 ký tự cuối và dời dấu thanh thay vì xóa trắng cả từ.
        if focus.commit_mode == CommitMode::Composition
            && self.history.len() <= 1
            && self.rendered.chars().count() > 1
        {
            let _ = self.rendered.pop();
            let mut chars: Vec<char> = self.rendered.chars().collect();
            self.relocate_existing_tone(&mut chars);
            self.rendered = chars.into_iter().collect();
            self.raw_ascii = keys_for(&self.rendered, self.config.method);
            self.reverted_raw = self.reverted_raw && self.rendered.is_ascii();
            self.history.clear();
            self.push_snapshot();
            self.retyped = (!self.reverted_raw).then(String::new);
            return ImeAction::UpdatePreedit {
                cursor_chars: self.rendered.chars().count(),
                text: self.rendered.clone(),
                epoch: event.epoch,
            };
        }

        // Composition mode: pop current snapshot and restore exact prior snapshot (0 backspaces).
        let _ = self.history.pop();
        if let Some(mut last) = self.history.last().cloned() {
            self.raw_ascii = std::mem::take(&mut last.raw_ascii);
            self.rendered = std::mem::take(&mut last.rendered);
            self.reverted_raw = last.reverted_raw;
        } else {
            self.clear_active_word();
        }

        match focus.commit_mode {
            CommitMode::Composition => ImeAction::UpdatePreedit {
                cursor_chars: self.rendered.chars().count(),
                text: self.rendered.clone(),
                epoch: event.epoch,
            },
            // In SafeCommit, buffered characters have NOT been sent to the remote PC yet,
            // so popping a buffered char MUST swallow Backspace locally (`NoOp`) instead of
            // deleting the previous committed word on the remote screen!
            CommitMode::SafeCommit => ImeAction::NoOp,
            CommitMode::LegacyInject | CommitMode::PassThrough => ImeAction::PassThrough,
        }
    }

    pub(super) fn remember(&mut self, word: WordSnapshot) {
        if self.committed.len() >= MAX_RECALL_WORDS {
            self.committed.remove(0);
        }
        self.committed.push(word);
    }

    /// `WordSnapshot` tự xóa trắng RAM khi bị hủy.
    pub(super) fn forget_committed(&mut self) {
        self.committed.clear();
    }

    /// Mốc ngay trước khi phím cuối làm Smart Restore tự trả cả từ về chữ thô.
    pub(super) fn snapshot_before_auto_restore(&self) -> Option<WordSnapshot> {
        let [.., before, last] = self.history.as_slice() else {
            return None;
        };
        let restored_by_last_key = last.reverted_raw
            && !before.reverted_raw
            && last.rendered == self.rendered
            && last.raw_ascii == self.rendered
            && !before.rendered.is_ascii()
            && last.raw_ascii.len() == before.raw_ascii.len() + 1
            && last.raw_ascii.starts_with(&before.raw_ascii);
        restored_by_last_key.then(|| before.clone())
    }

    /// Phát hành động cập nhật chữ phù hợp với chế độ chèn (`Composition` / `SafeCommit` / `LegacyInject`).
    pub(super) fn emit_delta(
        &mut self,
        focus: &FocusContext,
        event: &InputEvent,
        prev_rendered: &str,
    ) -> ImeAction {
        match focus.commit_mode {
            CommitMode::Composition => ImeAction::UpdatePreedit {
                cursor_chars: self.rendered.chars().count(),
                text: self.rendered.clone(),
                epoch: event.epoch,
            },
            CommitMode::SafeCommit => ImeAction::NoOp,
            CommitMode::LegacyInject => self.emit_legacy_delta(event, prev_rendered),
            CommitMode::PassThrough => ImeAction::PassThrough,
        }
    }

    /// Tính phần thay đổi tối thiểu (số Backspace + phần đuôi mới) để cập nhật chữ trên màn hình.
    pub(super) fn emit_legacy_delta(
        &mut self,
        event: &InputEvent,
        prev_rendered: &str,
    ) -> ImeAction {
        let next = self.rendered.clone();
        self.emit_legacy_replace_text(event, prev_rendered, next)
    }

    /// So tiền tố chung giữa chữ cũ và chữ mới để phát đúng số Backspace an toàn (≤ `max_backspaces_cap`).
    pub(super) fn emit_legacy_replace_text(
        &mut self,
        event: &InputEvent,
        prev_rendered: &str,
        next_text: String,
    ) -> ImeAction {
        let mut common = 0usize;
        let mut next_byte_offset = 0usize;
        for (a, b) in prev_rendered.chars().zip(next_text.chars()) {
            if a == b {
                common += 1;
                next_byte_offset += b.len_utf8();
            } else {
                break;
            }
        }
        let prev_char_count = prev_rendered.chars().count();
        let backspaces = prev_char_count.saturating_sub(common);

        // Chốt chặn trần Backspace: tuyệt đối không phát xóa lùi vượt quá giới hạn an toàn.
        if backspaces > self.config.max_backspaces_cap {
            self.reset_word();
            return ImeAction::ResetWord {
                reason: ResetReason::BackspaceCapExceeded,
                epoch: event.epoch,
            };
        }

        let suffix_slice = &next_text[next_byte_offset..];
        // Chỉ cho đi thẳng khi chữ cần thêm ĐÚNG là phím vừa bấm (`cc` → `ch` thì không phải).
        let is_typed_key =
            matches!(event.key, KeyCode::Char(c) if c.is_ascii() && suffix_slice.chars().eq([c]));
        if backspaces == 0 && is_typed_key {
            return ImeAction::PassThrough;
        }

        ImeAction::LegacyReplace {
            backspaces,
            text: suffix_slice.to_owned(),
            epoch: event.epoch,
        }
    }
}

/// Chuỗi phím gõ lại được đúng chữ đang hiện (dấu thanh gõ sau cùng).
pub(super) fn keys_for(text: &str, method: InputMethod) -> String {
    let pick = |telex: &'static str, vni: &'static str, viqr: &'static str| match method {
        InputMethod::Telex => telex,
        InputMethod::Vni => vni,
        InputMethod::Viqr => viqr,
    };
    let mut keys = String::with_capacity(text.len());
    let mut tone_key = "";
    for ch in text.chars() {
        if ch == 'đ' || ch == 'Đ' {
            keys.push(if ch == 'đ' { 'd' } else { 'D' });
            keys.push_str(pick("d", "9", "d"));
            continue;
        }
        let Some((base, tone, upper)) = decompose_vowel(ch) else {
            keys.push(ch);
            continue;
        };
        let plain = compose_vowel(base, Tone::None, false);
        let (letter, mark) = match plain {
            'ă' => ('a', pick("w", "8", "(")),
            'â' => ('a', pick("a", "6", "^")),
            'ê' => ('e', pick("e", "6", "^")),
            'ô' => ('o', pick("o", "6", "^")),
            'ơ' => ('o', pick("w", "7", "+")),
            'ư' => ('u', pick("w", "7", "+")),
            other => (other, ""),
        };
        keys.push(if upper {
            letter.to_ascii_uppercase()
        } else {
            letter
        });
        keys.push_str(mark);
        match tone {
            Tone::None => {}
            Tone::Acute => tone_key = pick("s", "1", "'"),
            Tone::Grave => tone_key = pick("f", "2", "`"),
            Tone::Hook => tone_key = pick("r", "3", "?"),
            Tone::Tilde => tone_key = pick("x", "4", "~"),
            Tone::Dot => tone_key = pick("j", "5", "."),
        }
    }
    keys.push_str(tone_key);
    keys
}

/// "ưă" không có trong tiếng Việt: phím `w` gõ lại là của chữ "ư" đã có sẵn ("sư" + "awr" = "sửa").
pub(super) fn has_horn_before_breve(word: &str) -> bool {
    let mut previous = None;
    word.chars().any(|c| {
        let base = decompose_vowel(c).map(|(base, _, _)| base);
        let found = previous == Some(VowelBase::UHorn) && base == Some(VowelBase::ABreve);
        previous = base;
        found
    })
}
