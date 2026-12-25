// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Core Vietnamese IME state machine (`EnViEngine`).
//!
//! Guarantees:
//! - Zero `unsafe`, zero `unwrap`/`expect`/`panic`.
//! - Snapshot history stack for exact Backspace/Undo (never guesses backspace counts).
//! - Two-way `focus_epoch` + `seq` guard and `max_backspaces_cap`.
//! - Smart Restore + `RevertRaw` + per-app conflict auto-yield + `RedactedRingBuffer`.

use std::collections::BTreeSet;

use ime_protocol::{
    CommitMode, ConflictSignal, DiagnosticEntry, EpochToken, FocusContext, ImeAction, InputEvent,
    InputMethod, KeyCode, LayoutConfig, RedactedRingBuffer, ResetReason,
};

use crate::autocorrect::autocorrect_vietnamese_word;
use crate::dictionary::BoundedDictionary;
use crate::smart_restore::{
    is_code_word_in_editor, is_english_exception_word, should_smart_restore,
};
use crate::tables::{
    compose_vowel, decompose_vowel, find_vowel_nucleus_indices, is_vietnamese_vowel,
    select_tone_target, toggle_d_stroke, vn_to_lower, Tone, VowelBase,
};
use crate::vn_dict_generated::is_valid_vietnamese_syllable;

/// Hard cap on tracked word length to prevent unbounded memory/backspace growth.
pub const MAX_WORD_CHARS: usize = 64;
/// Số ký tự ngăn cách tối đa còn xóa lùi qua mà vẫn nhớ lại được từ.
const MAX_RECALL_WORDS: usize = 32;

/// Immutable snapshot of word composition state after each keystroke.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WordSnapshot {
    raw_ascii: String,
    rendered: String,
    reverted_raw: bool,
    /// Trạng thái trước khi dấu cách sửa / trả từ: gõ tiếp sau khi xóa dấu cách phải ghép từ đây.
    unfinished: Option<(String, bool)>,
}

/// Overwrite a `String`'s UTF-8 buffer (up to full capacity) with NUL bytes using
/// `black_box` + `compiler_fence` so LLVM Dead-Store Elimination cannot strip the wipe,
/// preventing sensitive input (e.g. passwords) from lingering in heap memory.
fn zeroize_string(s: &mut String) {
    let cap = s.capacity();
    if cap == 0 {
        return;
    }
    s.clear();
    for _ in 0..cap {
        s.push('\0');
    }
    std::hint::black_box(s.as_bytes());
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    s.clear();
}

impl Drop for WordSnapshot {
    fn drop(&mut self) {
        zeroize_string(&mut self.raw_ascii);
        zeroize_string(&mut self.rendered);
        if let Some((composed, _)) = &mut self.unfinished {
            zeroize_string(composed);
        }
    }
}

impl Drop for EnViEngine {
    fn drop(&mut self) {
        self.reset_word();
    }
}

/// Vị trí trong câu, cho tính năng viết hoa đầu câu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sentence {
    Inside,
    /// Vừa gõ `. ! ?`: phải có cách / Enter mới tính là hết câu (`google.com`).
    Ended,
    Ready,
}

impl Sentence {
    fn after(self, key: KeyCode) -> Self {
        match key {
            KeyCode::Char('.' | '!' | '?') => Self::Ended,
            KeyCode::Enter => Self::Ready,
            KeyCode::Space if self != Self::Inside => Self::Ready,
            _ => Self::Inside,
        }
    }
}

/// Pure, zero-dependency Vietnamese IME engine.
#[derive(Debug, Clone)]
pub struct EnViEngine {
    config: LayoutConfig,
    state_epoch: u64,
    last_seq: u64,
    history: Vec<WordSnapshot>,
    raw_ascii: String,
    rendered: String,
    reverted_raw: bool,
    /// Các từ đã chốt còn nằm trước con trỏ, mỗi mục ứng với MỘT ký tự ngăn cách trên màn hình
    /// (mục rỗng = dấu cách thừa). Xóa lùi tới đâu nhớ lại tới đó, nhờ vậy sửa được cả câu dài.
    committed: Vec<WordSnapshot>,
    sentence: Sentence,
    /// Có giá trị khi vừa nhớ lại một từ đã bị dấu cách sửa; dùng ở phím chữ kế tiếp.
    resume: Option<(String, bool)>,
    bypassed_apps: BTreeSet<String>,
    dictionary: BoundedDictionary,
    diagnostics: RedactedRingBuffer<128>,
}

impl EnViEngine {
    #[must_use]
    pub fn new(config: LayoutConfig) -> Self {
        let max_dict = config.max_dict_bytes;
        Self {
            config,
            state_epoch: 0,
            last_seq: 0,
            history: Vec::with_capacity(MAX_WORD_CHARS),
            raw_ascii: String::with_capacity(MAX_WORD_CHARS),
            rendered: String::with_capacity(MAX_WORD_CHARS),
            reverted_raw: false,
            committed: Vec::with_capacity(MAX_RECALL_WORDS),
            resume: None,
            sentence: Sentence::Inside,
            bypassed_apps: BTreeSet::new(),
            dictionary: BoundedDictionary::new(max_dict),
            diagnostics: RedactedRingBuffer::new(),
        }
    }

    #[must_use]
    pub const fn config(&self) -> &LayoutConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: LayoutConfig) {
        self.config = config;
    }

    #[must_use]
    pub fn dictionary_mut(&mut self) -> &mut BoundedDictionary {
        &mut self.dictionary
    }

    #[must_use]
    pub fn current_rendered(&self) -> &str {
        &self.rendered
    }

    #[must_use]
    pub fn current_raw(&self) -> &str {
        &self.raw_ascii
    }

    #[must_use]
    pub const fn state_epoch(&self) -> u64 {
        self.state_epoch
    }

    #[must_use]
    pub fn diagnostic_snapshot(&self) -> Vec<DiagnosticEntry> {
        self.diagnostics.snapshot()
    }

    #[must_use]
    fn app_profile_key(focus: &FocusContext) -> String {
        let mut key = String::with_capacity(focus.app_id.len() + focus.class_name.len() + 1);
        key.push_str(&focus.app_id);
        key.push('|');
        key.push_str(&focus.class_name);
        key
    }

    #[must_use]
    pub fn is_app_bypassed(&self, focus: &FocusContext) -> bool {
        self.bypassed_apps.contains(&Self::app_profile_key(focus))
    }

    /// Record an external OS/editor conflict signal; automatically yields per `app_id + class_name`
    /// on preedit overlap, duplicate characters, or swallowed tones.
    pub fn report_conflict(
        &mut self,
        focus: &FocusContext,
        epoch: EpochToken,
        signal: ConflictSignal,
    ) -> ImeAction {
        self.diagnostics.push(
            DiagnosticEntry {
                epoch,
                scan_code: 0,
                virtual_key: 0,
                commit_mode: focus.commit_mode,
                rtt_ms: match signal {
                    ConflictSignal::HighLatencyMs(ms) => ms,
                    _ => 0,
                },
                conflict: signal,
                redacted_key: '*',
            },
            true,
        );
        self.reset_word();
        self.state_epoch = focus.focus_epoch;

        match signal {
            ConflictSignal::PreeditOverlap
            | ConflictSignal::DuplicateChar
            | ConflictSignal::SwallowedTone => {
                self.bypassed_apps.insert(Self::app_profile_key(focus));
                ImeAction::YieldToApp {
                    app_id: focus.app_id.clone(),
                    class_name: focus.class_name.clone(),
                    reason: ResetReason::ConflictAutoYield,
                    epoch,
                }
            }
            ConflictSignal::HighLatencyMs(_) => ImeAction::ResetWord {
                reason: ResetReason::LagThresholdExceeded,
                epoch,
            },
            ConflictSignal::EpochDrift => ImeAction::ResetWord {
                reason: ResetReason::EpochMismatch,
                epoch,
            },
            ConflictSignal::ClipboardSequenceMismatch | ConflictSignal::None => {
                ImeAction::ResetWord {
                    reason: ResetReason::WordBoundary,
                    epoch,
                }
            }
        }
    }

    /// Clear current word buffer, snapshot history, and post-space recall state (zeroizes RAM).
    pub fn reset_word(&mut self) {
        for snap in &mut self.history {
            zeroize_string(&mut snap.raw_ascii);
            zeroize_string(&mut snap.rendered);
        }
        self.history.clear();
        zeroize_string(&mut self.raw_ascii);
        zeroize_string(&mut self.rendered);
        self.reverted_raw = false;
        self.resume = None;
        for mut last in self.committed.drain(..) {
            zeroize_string(&mut last.raw_ascii);
            zeroize_string(&mut last.rendered);
        }
    }

    /// Xóa từ đang gõ, giữ các từ đã chốt phía trước.
    fn clear_active_word(&mut self) {
        self.sentence = Sentence::Inside;
        self.resume = None;
        for snap in &mut self.history {
            zeroize_string(&mut snap.raw_ascii);
            zeroize_string(&mut snap.rendered);
        }
        self.history.clear();
        zeroize_string(&mut self.raw_ascii);
        zeroize_string(&mut self.rendered);
        self.reverted_raw = false;
    }

    /// Core pure transition: `(state_epoch, focus_epoch, event) -> ImeAction`.
    pub fn process_event(&mut self, focus: &FocusContext, event: &InputEvent) -> ImeAction {
        // 1. Ignore our own synthetic injected keystrokes to prevent infinite hook loops.
        if event.is_synthetic {
            return ImeAction::NoOp;
        }

        // 2. Always record redacted diagnostic telemetry (never stores raw text).
        let lag_exceeded = event.rtt_ms > self.config.max_lag_ms;
        let epoch_mismatch = self.state_epoch != 0
            && (event.epoch.focus_epoch != self.state_epoch
                || focus.focus_epoch != self.state_epoch);

        self.diagnostics.push(
            DiagnosticEntry {
                epoch: event.epoch,
                scan_code: event.scan_code,
                virtual_key: event.virtual_key,
                commit_mode: focus.commit_mode,
                rtt_ms: event.rtt_ms,
                conflict: if epoch_mismatch {
                    ConflictSignal::EpochDrift
                } else if lag_exceeded {
                    ConflictSignal::HighLatencyMs(event.rtt_ms)
                } else {
                    ConflictSignal::None
                },
                redacted_key: '*',
            },
            true,
        );

        // 3. Instant hotkeys (always honored regardless of lag/bypass).
        match event.key {
            KeyCode::HotkeyPanicReset => {
                self.reset_word();
                self.state_epoch = focus.focus_epoch;
                self.last_seq = event.epoch.seq;
                return ImeAction::ResetWord {
                    reason: ResetReason::PanicHotkey,
                    epoch: event.epoch,
                };
            }
            KeyCode::HotkeyRevertRaw => {
                return self.handle_revert_raw(focus, event);
            }
            _ => {}
        }

        // 4. Secure input / PassThrough / bypassed app -> never touch keystrokes.
        if focus.is_secure_input
            || focus.commit_mode == CommitMode::PassThrough
            || self.is_app_bypassed(focus)
        {
            self.reset_word();
            self.state_epoch = focus.focus_epoch;
            self.last_seq = event.epoch.seq;
            return ImeAction::PassThrough;
        }

        // 5. Two-way Epoch Guard: any focus change resets word & cancels stale backspaces.
        if self.state_epoch == 0 {
            self.state_epoch = focus.focus_epoch;
        } else if event.epoch.focus_epoch != focus.focus_epoch {
            // Stale event from a previous focus epoch arrived late: drop safely.
            self.reset_word();
            self.state_epoch = focus.focus_epoch;
            return ImeAction::ResetWord {
                reason: ResetReason::EpochMismatch,
                epoch: event.epoch,
            };
        } else if focus.focus_epoch != self.state_epoch {
            self.reset_word();
            self.state_epoch = focus.focus_epoch;
        }

        // 6. Lag Guard: if RTT exceeds threshold while composing in legacy/remote mode, reset cleanly.
        if lag_exceeded && !self.rendered.is_empty() {
            self.reset_word();
            self.last_seq = event.epoch.seq;
            return ImeAction::ResetWord {
                reason: ResetReason::LagThresholdExceeded,
                epoch: event.epoch,
            };
        }

        // 7. Command modifiers (Ctrl/Alt/Meta) break word context cleanly.
        if event.modifiers.has_command_modifier() {
            self.reset_word();
            self.last_seq = event.epoch.seq;
            return ImeAction::PassThrough;
        }

        self.last_seq = event.epoch.seq;

        let capital = match event.key {
            KeyCode::Char(c)
                if self.config.auto_capitalize
                    && self.sentence == Sentence::Ready
                    && self.rendered.is_empty()
                    && c.is_ascii_lowercase() =>
            {
                Some(c.to_ascii_uppercase())
            }
            _ => None,
        };
        let next = self.sentence.after(event.key);
        let action = match capital {
            Some(upper) => self.type_capital(focus, event, upper),
            None => self.dispatch(focus, event),
        };
        // Gán sau khi xử lý: `reset_word` bên trong (Enter, từ mới) không được xóa mất trạng thái câu.
        self.sentence = next;
        action
    }

    /// Gõ chữ đầu câu dưới dạng hoa; phím gốc là chữ thường nên không thể cho đi thẳng.
    fn type_capital(&mut self, focus: &FocusContext, event: &InputEvent, upper: char) -> ImeAction {
        match self.handle_char(focus, event, upper) {
            ImeAction::PassThrough if focus.commit_mode == CommitMode::LegacyInject => {
                ImeAction::LegacyReplace {
                    backspaces: 0,
                    text: upper.to_string(),
                    epoch: event.epoch,
                }
            }
            action => action,
        }
    }

    fn dispatch(&mut self, focus: &FocusContext, event: &InputEvent) -> ImeAction {
        match event.key {
            KeyCode::Backspace => self.handle_backspace(focus, event),
            KeyCode::Space | KeyCode::Enter | KeyCode::Tab => self.handle_boundary(focus, event),
            KeyCode::Escape | KeyCode::Navigation | KeyCode::Other => {
                let had_word = !self.rendered.is_empty();
                self.reset_word();
                if had_word && focus.commit_mode == CommitMode::Composition {
                    ImeAction::ResetWord {
                        reason: ResetReason::WordBoundary,
                        epoch: event.epoch,
                    }
                } else {
                    ImeAction::PassThrough
                }
            }
            KeyCode::Char(ch) => self.handle_char(focus, event, ch),
            KeyCode::HotkeyRevertRaw | KeyCode::HotkeyPanicReset => ImeAction::NoOp,
        }
    }

    fn handle_revert_raw(&mut self, focus: &FocusContext, event: &InputEvent) -> ImeAction {
        if self.raw_ascii.is_empty() || self.rendered == self.raw_ascii {
            self.reverted_raw = true;
            return ImeAction::NoOp;
        }
        let prev = self.rendered.clone();
        self.rendered = self.raw_ascii.clone();
        self.reverted_raw = true;
        self.push_snapshot();
        self.emit_delta(focus, event, &prev)
    }

    fn handle_backspace(&mut self, focus: &FocusContext, event: &InputEvent) -> ImeAction {
        if self.rendered.is_empty() {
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
            if tone_moved {
                return self.emit_legacy_replace_text(event, &on_screen, self.rendered.clone());
            }
            return ImeAction::PassThrough;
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

    /// Dòng đang gõ đã có chữ Việt: đang chat / ghi chú chứ không phải viết code.
    fn line_has_vietnamese(&self) -> bool {
        self.committed.iter().any(|w| !w.rendered.is_ascii())
    }

    fn handle_boundary(&mut self, focus: &FocusContext, event: &InputEvent) -> ImeAction {
        if self.rendered.is_empty() {
            // Thêm một dấu cách / dấu câu sau từ đã chốt (24/12): con trỏ không còn sát từ đó,
            // nhớ lại sẽ làm phím sau xóa lấn vào dấu cách của người dùng.
            if is_recallable_separator(event.key) && !self.committed.is_empty() {
                self.remember(WordSnapshot {
                    raw_ascii: String::new(),
                    rendered: String::new(),
                    reverted_raw: false,
                    unfinished: None,
                });
            } else {
                self.forget_committed();
            }
            return ImeAction::PassThrough;
        }

        // 1. Macro expansion check on Space/punctuation boundary (NOT Enter/Tab so IDE/Omnibox autocomplete never misfires)
        // 2. Boundary-only English exception restore (also heals double-tone undo English words like `pass`, `buffer`, `error`)
        // 3. Deterministic Vietnamese fast-typing auto-correction
        let mut final_text = self.rendered.clone();
        let allow_macro = !matches!(event.key, KeyCode::Enter | KeyCode::Tab);
        if allow_macro {
            if let Some(expanded) = self.dictionary.lookup_smart_case(&self.raw_ascii) {
                final_text = expanded;
            }
        }
        if self.config.quick_typing && !self.reverted_raw && !self.config.macros_only {
            if let Some(full) = quick_coda(&final_text) {
                final_text = full;
            }
        }
        if final_text == self.rendered {
            if self.config.smart_restore
                && !self.reverted_raw
                && (is_english_exception_word(&self.raw_ascii, &self.rendered)
                    || (is_code_word_in_editor(&self.raw_ascii, &focus.app_id)
                        && !self.line_has_vietnamese()))
            {
                final_text = self.raw_ascii.clone();
            } else if self.config.smart_restore
                && self.reverted_raw
                && self.rendered != self.raw_ascii
                && self.raw_ascii.is_ascii()
                && self.rendered.is_ascii()
                && self.raw_ascii.len() >= 4
                && self.raw_ascii.len() == self.rendered.len() + 1
                && !crate::en_dict_generated::is_common_english_exception(&self.rendered)
                && crate::en_dict_generated::is_common_english_exception(&self.raw_ascii)
            {
                // Heal English double-letter words where Telex tone-undo ate 1 letter (`pass`->`pas`, `buffer`->`bufer`, `error`->`eror`).
                final_text = self.raw_ascii.clone();
            } else if self.config.auto_correct && !self.reverted_raw {
                if let Some(corrected) = autocorrect_vietnamese_word(&final_text) {
                    final_text = corrected;
                }
            }
        }

        let prev = self.rendered.clone();
        // Không âm tiết Việt nào kết thúc bằng "ươ": `thuowr` là "thuở", không phải "thưở".
        if final_text == prev {
            final_text = unhorn_open_uo(final_text);
        }
        // Nhớ lại từ vừa chốt, kể cả khi nó vừa được sửa hay trả về tiếng Anh: nếu bỏ, mọi từ
        // đứng trước cũng mất theo. Gõ tắt và Enter/Tab thì quên hết (màn hình đã khác).
        let expanded = allow_macro && self.dictionary.lookup_smart_case(&self.raw_ascii).is_some();
        let remembered = (is_recallable_separator(event.key) && !expanded).then(|| {
            // Từ đã trả về chữ thô thì giữ nguyên chữ thô khi xóa lùi tới.
            let literal = final_text != prev && final_text == self.raw_ascii;
            WordSnapshot {
                raw_ascii: self.raw_ascii.clone(),
                rendered: final_text.clone(),
                reverted_raw: self.reverted_raw || literal,
                unfinished: (final_text != prev).then(|| (prev.clone(), self.reverted_raw)),
            }
        });
        self.clear_active_word();
        match remembered {
            Some(word) => self.remember(word),
            None => self.forget_committed(),
        }

        let sep = match event.key {
            KeyCode::Space => Some(' '),
            KeyCode::Char(c) => Some(c),
            _ => None,
        };

        match focus.commit_mode {
            CommitMode::Composition => {
                if let Some(s) = sep {
                    final_text.push(s);
                }
                ImeAction::CommitComposition {
                    text: final_text,
                    epoch: event.epoch,
                }
            }
            CommitMode::SafeCommit => {
                if let Some(s) = sep {
                    final_text.push(s);
                }
                ImeAction::SafeCommitText {
                    text: final_text,
                    epoch: event.epoch,
                }
            }
            CommitMode::LegacyInject => {
                if final_text != prev {
                    if let Some(s) = sep {
                        final_text.push(s);
                    }
                    self.emit_legacy_replace_text(event, &prev, final_text)
                } else {
                    ImeAction::PassThrough
                }
            }
            CommitMode::PassThrough => ImeAction::PassThrough,
        }
    }

    fn handle_char(&mut self, focus: &FocusContext, event: &InputEvent, ch: char) -> ImeAction {
        let is_viqr_mod = self.config.method == InputMethod::Viqr
            && matches!(ch, '\'' | '^' | '(' | '+' | '.' | '?' | '~' | '`');
        let is_telex_bracket =
            self.config.method == InputMethod::Telex && matches!(ch, '[' | ']' | '{' | '}');
        // Only treat `.` `/` `:` `_` `@` `-` as URL/code connectors while the word is still pure ASCII;
        // once Vietnamese diacritics exist, punctuation ends the Vietnamese word cleanly (`được.`, `việt/anh`, `không:`).
        let is_ascii_connector = self.rendered.is_ascii()
            && !self.rendered.is_empty()
            && matches!(ch, '.' | ':' | '/' | '_' | '@' | '-');

        if !ch.is_ascii_alphanumeric() && !is_viqr_mod && !is_telex_bracket && !is_ascii_connector {
            return self.handle_boundary(focus, event);
        }

        if self.raw_ascii.chars().count() >= MAX_WORD_CHARS {
            // Stay in `reverted_raw` PassThrough until a real word boundary (Space/Enter/Tab)
            // so char 65+ of a long URL/code token NEVER starts a new Vietnamese word mid-token.
            self.reverted_raw = true;
            // Phím này không vào bộ đệm nên số ký tự trên màn hình không còn khớp: quên các từ trước.
            self.forget_committed();
            return ImeAction::PassThrough;
        }

        if self.config.macros_only {
            let prev = self.rendered.clone();
            self.raw_ascii.push(ch);
            self.rendered.push(ch);
            self.reverted_raw = true;
            self.push_snapshot();
            return self.emit_delta(focus, event, &prev);
        }

        let prev_rendered = self.rendered.clone();
        if let Some((composed, reverted)) = self.resume.take() {
            self.rendered = composed;
            self.reverted_raw = reverted;
        }
        if self.config.quick_typing {
            if let Some(second) = quick_double(&self.rendered, ch) {
                self.raw_ascii.push(second);
                self.rendered.push(second);
                self.push_snapshot();
                return self.emit_delta(focus, event, &prev_rendered);
            }
            if let Some(onset) = quick_onset(&self.raw_ascii, ch) {
                self.raw_ascii = onset.clone();
                self.rendered = onset;
                self.reverted_raw = false;
            }
        }
        self.raw_ascii.push(ch);

        if self.reverted_raw {
            if !self.try_apply_double_o_vietnamese_tone(ch) {
                self.rendered.push(ch);
            }
        } else {
            let mut skip_smart_restore = false;
            let transformed = self.apply_key_to_rendered(ch, &mut skip_smart_restore);
            if !transformed {
                self.rendered.push(ch);
                // Free-order typing ("gõ dấu tự do"): when a new vowel or coda consonant is appended
                // after an already-toned vowel (e.g., `tofan` -> `toàn`, `gifa` -> `già`, `qusa` -> `quá`,
                // `dduwocj` -> `được`), upgrade `ưo` + coda -> `ươ` and relocate any active tone cleanly.
                if ch.is_ascii_alphabetic() {
                    let mut chars: Vec<char> = self.rendered.chars().collect();
                    self.auto_upgrade_uo_with_coda(&mut chars);
                    self.relocate_existing_tone(&mut chars);
                    self.rendered = chars.into_iter().collect();
                }
            }
            if !skip_smart_restore
                && self.config.smart_restore
                && should_smart_restore(&self.raw_ascii, &self.rendered)
                // Gõ nhanh: "tíg" chưa phải âm tiết nhưng dấu cách sẽ đổi thành "tíng".
                && !(self.config.quick_typing && quick_coda(&self.rendered).is_some())
            {
                self.rendered = self.raw_ascii.clone();
                self.reverted_raw = true;
            }
        }

        self.push_snapshot();
        self.emit_delta(focus, event, &prev_rendered)
    }

    /// Allow Vietnamese tone marks after double-`o` undo specifically for valid Vietnamese
    /// `ooc` (`soóc`, `moóc`, `boóc`) and `oong` (`goòng`, `boóng`, `xoóng`) syllables,
    /// without ever affecting English `oo` words (`roof`, `poor`, `books`, `cool`, `soon`).
    fn try_apply_double_o_vietnamese_tone(&mut self, ch: char) -> bool {
        if self.config.method != InputMethod::Telex {
            return false;
        }
        let tone = match ch.to_ascii_lowercase() {
            's' => Tone::Acute,
            'f' => Tone::Grave,
            'r' => Tone::Hook,
            'x' => Tone::Tilde,
            'j' => Tone::Dot,
            _ => return false,
        };
        let lower = vn_to_lower(&self.rendered);
        let is_ooc = lower.ends_with("ooc") && matches!(tone, Tone::Acute | Tone::Dot);
        let is_oong = lower.ends_with("oong");
        if !is_ooc && !is_oong {
            return false;
        }
        let mut chars: Vec<char> = self.rendered.chars().collect();
        let target_idx = if is_ooc {
            chars.len().saturating_sub(2)
        } else {
            chars.len().saturating_sub(3)
        };
        if let Some(&target_ch) = chars.get(target_idx) {
            if let Some((VowelBase::O, Tone::None, upper)) = decompose_vowel(target_ch) {
                chars[target_idx] = compose_vowel(VowelBase::O, tone, upper);
                self.rendered = chars.into_iter().collect();
                return true;
            }
        }
        false
    }

    fn remember(&mut self, word: WordSnapshot) {
        if self.committed.len() >= MAX_RECALL_WORDS {
            self.committed.remove(0);
        }
        self.committed.push(word);
    }

    /// `WordSnapshot` tự xóa trắng RAM khi bị hủy.
    fn forget_committed(&mut self) {
        self.committed.clear();
    }

    /// Mốc ngay trước khi phím cuối làm Smart Restore tự trả cả từ về chữ thô.
    fn snapshot_before_auto_restore(&self) -> Option<WordSnapshot> {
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

    fn push_snapshot(&mut self) {
        if self.history.len() >= MAX_WORD_CHARS {
            self.history.remove(0);
        }
        self.history.push(WordSnapshot {
            raw_ascii: self.raw_ascii.clone(),
            rendered: self.rendered.clone(),
            reverted_raw: self.reverted_raw,
            unfinished: None,
        });
    }

    fn emit_delta(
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
            CommitMode::SafeCommit => ImeAction::NoOp, // buffered until boundary in SafeCommit
            CommitMode::LegacyInject => self.emit_legacy_delta(event, prev_rendered),
            CommitMode::PassThrough => ImeAction::PassThrough,
        }
    }

    fn emit_legacy_delta(&mut self, event: &InputEvent, prev_rendered: &str) -> ImeAction {
        let next = self.rendered.clone();
        self.emit_legacy_replace_text(event, prev_rendered, next)
    }

    fn emit_legacy_replace_text(
        &mut self,
        event: &InputEvent,
        prev_rendered: &str,
        next_text: String,
    ) -> ImeAction {
        // Zero-allocation common-prefix diff between `prev_rendered` and `next_text`.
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

        // Hard Backspace Cap Guard: never emit destructive cross-word/cross-line backspaces.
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
            // Pure single ASCII append with no transformation -> let OS type natively.
            return ImeAction::PassThrough;
        }

        ImeAction::LegacyReplace {
            backspaces,
            text: suffix_slice.to_owned(),
            epoch: event.epoch,
        }
    }

    /// Apply Vietnamese Telex / VNI / VIQR transformation rule for `ch` onto `self.rendered`.
    /// Returns `true` if `ch` was consumed as a diacritic/tone modifier.
    fn apply_key_to_rendered(&mut self, ch: char, skip_smart_restore: &mut bool) -> bool {
        let mut chars: Vec<char> = self.rendered.chars().collect();
        if chars.is_empty() {
            // Telex extended: standalone leading `w` -> `ư` (when enabled), `[` -> `ơ`, `]` -> `ư`.
            if self.config.method == InputMethod::Telex {
                let mapped = match ch {
                    'w' if self.config.w_standalone_u_horn => Some('ư'),
                    'W' if self.config.w_standalone_u_horn => Some('Ư'),
                    ']' => Some('ư'),
                    '}' => Some('Ư'),
                    '[' => Some('ơ'),
                    '{' => Some('Ơ'),
                    _ => None,
                };
                if let Some(v) = mapped {
                    chars.push(v);
                    self.rendered = chars.into_iter().collect();
                    return true;
                }
            }
            return false;
        }
        let applied = match self.config.method {
            InputMethod::Telex => self.apply_telex(&mut chars, ch, skip_smart_restore),
            InputMethod::Vni => self.apply_vni(&mut chars, ch, skip_smart_restore),
            InputMethod::Viqr => self.apply_viqr(&mut chars, ch, skip_smart_restore),
        };
        if applied {
            self.rendered = chars.into_iter().collect();
        }
        applied
    }

    fn apply_telex(
        &mut self,
        chars: &mut Vec<char>,
        ch: char,
        skip_smart_restore: &mut bool,
    ) -> bool {
        let lower = ch.to_ascii_lowercase();
        match lower {
            // Tone keys
            's' => self.apply_tone_telex(chars, Tone::Acute, ch, skip_smart_restore),
            'f' => self.apply_tone_telex(chars, Tone::Grave, ch, skip_smart_restore),
            'r' => self.apply_tone_telex(chars, Tone::Hook, ch, skip_smart_restore),
            'x' => self.apply_tone_telex(chars, Tone::Tilde, ch, skip_smart_restore),
            'j' => self.apply_tone_telex(chars, Tone::Dot, ch, skip_smart_restore),
            'z' => self.remove_tone(chars),
            // Double-d -> đ (and đ + d -> dd undo)
            'd' => self.apply_d_stroke(chars, ch, skip_smart_restore),
            // Circumflex: aa->â (and â+a->aa undo), ee->ê, oo->ô
            'a' => self.apply_circumflex(
                chars,
                VowelBase::A,
                VowelBase::ACirc,
                ch,
                skip_smart_restore,
            ),
            'e' => self.apply_circumflex(
                chars,
                VowelBase::E,
                VowelBase::ECirc,
                ch,
                skip_smart_restore,
            ),
            'o' => self.apply_circumflex(
                chars,
                VowelBase::O,
                VowelBase::OCirc,
                ch,
                skip_smart_restore,
            ),
            // Horn/breve: aw->ă, ow->ơ, uw->ư, uow->ươ, standalone w->ư, ww/aww/oww/uww undo
            'w' => self.apply_telex_w(chars, ch, skip_smart_restore),
            // Telex quick brackets: `[` -> `ơ`, `]` -> `ư`
            '[' | '{' => {
                chars.push(if ch == '{' { 'Ơ' } else { 'ơ' });
                true
            }
            ']' | '}' => {
                chars.push(if ch == '}' { 'Ư' } else { 'ư' });
                true
            }
            _ => false,
        }
    }

    fn apply_vni(
        &mut self,
        chars: &mut Vec<char>,
        ch: char,
        skip_smart_restore: &mut bool,
    ) -> bool {
        match ch {
            '1' => self.apply_tone_telex(chars, Tone::Acute, ch, skip_smart_restore),
            '2' => self.apply_tone_telex(chars, Tone::Grave, ch, skip_smart_restore),
            '3' => self.apply_tone_telex(chars, Tone::Hook, ch, skip_smart_restore),
            '4' => self.apply_tone_telex(chars, Tone::Tilde, ch, skip_smart_restore),
            '5' => self.apply_tone_telex(chars, Tone::Dot, ch, skip_smart_restore),
            '0' => self.remove_tone(chars),
            '6' => {
                if self.apply_circumflex_no_undo(chars, VowelBase::A, VowelBase::ACirc)
                    || self.apply_circumflex_no_undo(chars, VowelBase::E, VowelBase::ECirc)
                    || self.apply_circumflex_no_undo(chars, VowelBase::O, VowelBase::OCirc)
                {
                    return true;
                }
                // Double-6 undo (`a66` -> `a6`, `e66` -> `e6`, `o66` -> `o6`)
                for idx in (0..chars.len()).rev() {
                    if let Some((base, tone, upper)) = decompose_vowel(chars[idx]) {
                        let plain = match base {
                            VowelBase::ACirc => Some(VowelBase::A),
                            VowelBase::ECirc => Some(VowelBase::E),
                            VowelBase::OCirc => Some(VowelBase::O),
                            _ => None,
                        };
                        if let Some(p) = plain {
                            chars[idx] = compose_vowel(p, tone, upper);
                            chars.push('6');
                            self.reverted_raw = true;
                            *skip_smart_restore = true;
                            return true;
                        }
                    }
                }
                false
            }
            '7' => {
                if self.apply_horn_only(chars) {
                    return true;
                }
                // Double-7 undo (`u77` -> `u7`, `o77` -> `o7`, `uo77` -> `uo7`)
                for idx in (0..chars.len()).rev() {
                    if let Some((base, tone, upper)) = decompose_vowel(chars[idx]) {
                        let plain = match base {
                            VowelBase::OHorn => Some(VowelBase::O),
                            VowelBase::UHorn => Some(VowelBase::U),
                            _ => None,
                        };
                        if let Some(p) = plain {
                            chars[idx] = compose_vowel(p, tone, upper);
                            if base == VowelBase::OHorn && idx > 0 {
                                if let Some((VowelBase::UHorn, pt, pu)) =
                                    decompose_vowel(chars[idx - 1])
                                {
                                    chars[idx - 1] = compose_vowel(VowelBase::U, pt, pu);
                                }
                            }
                            chars.push('7');
                            self.reverted_raw = true;
                            *skip_smart_restore = true;
                            return true;
                        }
                    }
                }
                false
            }
            '8' => {
                if self.apply_breve_only(chars) {
                    return true;
                }
                // Double-8 undo (`a88` -> `a8`)
                for idx in (0..chars.len()).rev() {
                    if let Some((VowelBase::ABreve, tone, upper)) = decompose_vowel(chars[idx]) {
                        chars[idx] = compose_vowel(VowelBase::A, tone, upper);
                        chars.push('8');
                        self.reverted_raw = true;
                        *skip_smart_restore = true;
                        return true;
                    }
                }
                false
            }
            '9' => self.apply_d_stroke_toggle(chars),
            _ => false,
        }
    }

    fn apply_viqr(
        &mut self,
        chars: &mut Vec<char>,
        ch: char,
        skip_smart_restore: &mut bool,
    ) -> bool {
        match ch {
            '\'' => self.apply_tone_telex(chars, Tone::Acute, ch, skip_smart_restore),
            '`' => self.apply_tone_telex(chars, Tone::Grave, ch, skip_smart_restore),
            '?' => self.apply_tone_telex(chars, Tone::Hook, ch, skip_smart_restore),
            '~' => self.apply_tone_telex(chars, Tone::Tilde, ch, skip_smart_restore),
            '.' => self.apply_tone_telex(chars, Tone::Dot, ch, skip_smart_restore),
            '^' => {
                self.apply_circumflex_no_undo(chars, VowelBase::A, VowelBase::ACirc)
                    || self.apply_circumflex_no_undo(chars, VowelBase::E, VowelBase::ECirc)
                    || self.apply_circumflex_no_undo(chars, VowelBase::O, VowelBase::OCirc)
            }
            '+' => self.apply_horn_only(chars),
            '(' => self.apply_breve_only(chars),
            'd' | 'D' => self.apply_d_stroke_toggle(chars),
            _ => false,
        }
    }

    fn apply_d_stroke_toggle(&self, chars: &mut [char]) -> bool {
        if let Some(&first) = chars.first() {
            if let Some(toggled) = toggle_d_stroke(first) {
                chars[0] = toggled;
                return true;
            }
        }
        false
    }

    fn apply_d_stroke(
        &mut self,
        chars: &mut Vec<char>,
        ch: char,
        skip_smart_restore: &mut bool,
    ) -> bool {
        if let Some(&first) = chars.first() {
            if matches!(first, 'đ' | 'Đ') {
                // Triple-d undo: `ddd` -> `dd`
                chars[0] = if first == 'Đ' { 'D' } else { 'd' };
                chars.push(ch);
                self.reverted_raw = true;
                *skip_smart_restore = true;
                return true;
            }
            if let Some(toggled) = toggle_d_stroke(first) {
                chars[0] = toggled;
                return true;
            }
        }
        false
    }

    fn apply_circumflex_no_undo(
        &self,
        chars: &mut [char],
        plain: VowelBase,
        circ: VowelBase,
    ) -> bool {
        let mut changed = false;
        for idx in (0..chars.len()).rev() {
            if let Some((base, tone, upper)) = decompose_vowel(chars[idx]) {
                if base == plain {
                    chars[idx] = compose_vowel(circ, tone, upper);
                    changed = true;
                    break;
                }
            }
        }
        if changed {
            self.relocate_existing_tone(chars);
        }
        changed
    }

    fn apply_circumflex(
        &mut self,
        chars: &mut Vec<char>,
        plain: VowelBase,
        circ: VowelBase,
        ch: char,
        skip_smart_restore: &mut bool,
    ) -> bool {
        // Double-key undo: `aaa` -> `aa`, `eee` -> `ee`, `ooo` -> `oo` (essential for English words like `cool`, `free`).
        for idx in (0..chars.len()).rev() {
            if let Some((base, tone, upper)) = decompose_vowel(chars[idx]) {
                // `banana`: sau "â" đã là "nn", phím `a` này không phải hoàn tác mũ.
                if base == circ && !is_rhyme_tail(&chars[idx + 1..]) {
                    return false;
                }
                if base == circ {
                    chars[idx] = compose_vowel(plain, tone, upper);
                    chars.push(ch);
                    self.reverted_raw = true;
                    *skip_smart_restore = true;
                    return true;
                }
                if base == plain {
                    // Mũ chỉ nhảy qua nguyên âm có trong vần thật: ôi · âu ây · êu. Nhờ vậy `khoeo`,
                    // `khoao` giữ nguyên còn `toio`, `caua`, `tieue` vẫn ra tôi, câu, tiêu.
                    let impossible = chars[idx + 1..].iter().any(|&c| {
                        decompose_vowel(c).is_some_and(|(b, _, _)| {
                            !matches!(
                                (plain, b),
                                (VowelBase::O, VowelBase::I)
                                    | (VowelBase::A, VowelBase::U | VowelBase::Y)
                                    | (VowelBase::E, VowelBase::U)
                            )
                        })
                    });
                    if impossible {
                        return false;
                    }
                    chars[idx] = compose_vowel(circ, tone, upper);
                    self.relocate_existing_tone(chars);
                    return true;
                }
            }
        }
        false
    }

    fn apply_telex_w(
        &mut self,
        chars: &mut Vec<char>,
        ch: char,
        skip_smart_restore: &mut bool,
    ) -> bool {
        // 1. First apply any valid horn/breve upgrade (including `ưo` -> `ươ` in `dduwowngf`).
        if self.apply_horn_only(chars) || self.apply_breve_only(chars) {
            return true;
        }

        // 2. If no new horn/breve applies, undo repeated `w` (`ww` -> `w`, `aww` -> `aw`, `oww` -> `ow`, `uww` -> `uw`).
        for idx in (0..chars.len()).rev() {
            if let Some((base, tone, upper)) = decompose_vowel(chars[idx]) {
                let undo_plain = match base {
                    VowelBase::ABreve => Some(VowelBase::A),
                    VowelBase::OHorn => Some(VowelBase::O),
                    VowelBase::UHorn => Some(VowelBase::U),
                    _ => None,
                };
                if let Some(plain) = undo_plain {
                    let raw_chars: Vec<char> = self.raw_ascii.chars().collect();
                    let prev_was_w = raw_chars.len() >= 2
                        && raw_chars
                            .get(raw_chars.len().saturating_sub(2))
                            .is_some_and(|c| c.eq_ignore_ascii_case(&'w'));
                    // Standalone `w` + `w` -> `w` (no preceding `u` in raw_ascii before that `w`).
                    if base == VowelBase::UHorn
                        && prev_was_w
                        && idx + 1 == chars.len()
                        && (raw_chars.len() == 2
                            || !raw_chars
                                .get(raw_chars.len().saturating_sub(3))
                                .is_some_and(|c| c.eq_ignore_ascii_case(&'u')))
                    {
                        chars[idx] = if upper { 'W' } else { 'w' };
                    } else {
                        chars[idx] = compose_vowel(plain, tone, upper);
                        // Atomic `ươ` undo: undoing `ơ` also restores preceding `ư` -> `u` (`dduoww` -> `đuow`).
                        if base == VowelBase::OHorn && idx > 0 {
                            if let Some((VowelBase::UHorn, pt, pu)) =
                                decompose_vowel(chars[idx - 1])
                            {
                                chars[idx - 1] = compose_vowel(VowelBase::U, pt, pu);
                            }
                        }
                        chars.push(ch);
                    }
                    self.reverted_raw = true;
                    *skip_smart_restore = true;
                    return true;
                }
            }
        }

        // 3. Telex extended: `w` after consonant cluster with no vowel yet -> `ư` (e.g., `tw` -> `tư`, `ngw` -> `ngư`).
        if self.config.w_standalone_u_horn && find_vowel_nucleus_indices(chars).is_empty() {
            chars.push(if ch.is_ascii_uppercase() { 'Ư' } else { 'ư' });
            return true;
        }
        false
    }

    fn apply_horn_only(&self, chars: &mut [char]) -> bool {
        // Handle `uo` -> `ươ` and `uu` -> `ưu` pairs atomically.
        let vowels = find_vowel_nucleus_indices(chars);
        if vowels.len() >= 2 {
            let i0 = vowels[0];
            let i1 = vowels[1];
            if let (Some((b0, t0, u0)), Some((b1, t1, u1))) =
                (decompose_vowel(chars[i0]), decompose_vowel(chars[i1]))
            {
                if (b0 == VowelBase::U || b0 == VowelBase::UHorn)
                    && (b1 == VowelBase::O || b1 == VowelBase::OHorn)
                    && !(b0 == VowelBase::UHorn && b1 == VowelBase::OHorn)
                {
                    chars[i0] = compose_vowel(VowelBase::UHorn, t0, u0);
                    chars[i1] = compose_vowel(VowelBase::OHorn, t1, u1);
                    self.relocate_existing_tone(chars);
                    return true;
                }
                // `uu` -> `ưu` (`uuw` -> `ưu`, `luuw` -> `lưu`, `cuusw` -> `cứu`, `uu7` -> `ưu`).
                // Always horn the 1st `u` (`uư` / `ưư` do not exist in Vietnamese).
                if b0 == VowelBase::U && b1 == VowelBase::U {
                    chars[i0] = compose_vowel(VowelBase::UHorn, t0, u0);
                    self.relocate_existing_tone(chars);
                    return true;
                }
                // Already `ưu` or `ươ` (e.g. `lưu` + `w`, `hươu` + `w`):
                // do NOT horn the trailing `u` into `ưư` or `ươư`; let `apply_telex_w` undo cleanly.
                if (b0 == VowelBase::UHorn && b1 == VowelBase::U)
                    || (b0 == VowelBase::UHorn && b1 == VowelBase::OHorn)
                {
                    return false;
                }
            }
        }

        for idx in (0..chars.len()).rev() {
            if let Some((base, tone, upper)) = decompose_vowel(chars[idx]) {
                // `qu` is a consonant digraph in Vietnamese (`quặn`, `quăng`, `quắt`) — never horn `u` -> `ư` after `q`.
                if base == VowelBase::U && idx > 0 && chars[idx - 1].eq_ignore_ascii_case(&'q') {
                    continue;
                }
                // `oa` takes breve on `a` (`hoặc`, `xoắn`, `ngoặc`, `khoắc`) — `ơa` does not exist in Vietnamese.
                if base == VowelBase::O
                    && idx + 1 < chars.len()
                    && decompose_vowel(chars[idx + 1]).is_some_and(|(next_b, _, _)| {
                        matches!(next_b, VowelBase::A | VowelBase::ABreve | VowelBase::ACirc)
                    })
                {
                    continue;
                }
                let next = match base {
                    VowelBase::O => Some(VowelBase::OHorn),
                    VowelBase::U => Some(VowelBase::UHorn),
                    _ => None,
                };
                if let Some(target_base) = next {
                    chars[idx] = compose_vowel(target_base, tone, upper);
                    self.relocate_existing_tone(chars);
                    return true;
                }
            }
        }
        false
    }

    fn apply_breve_only(&self, chars: &mut [char]) -> bool {
        for idx in (0..chars.len()).rev() {
            if let Some((base, tone, upper)) = decompose_vowel(chars[idx]) {
                if base == VowelBase::A {
                    chars[idx] = compose_vowel(VowelBase::ABreve, tone, upper);
                    self.relocate_existing_tone(chars);
                    return true;
                }
            }
        }
        false
    }

    fn apply_tone_telex(
        &mut self,
        chars: &mut Vec<char>,
        new_tone: Tone,
        ch: char,
        skip_smart_restore: &mut bool,
    ) -> bool {
        let Some(target_idx) = select_tone_target(chars, self.config.tone_placement) else {
            return false;
        };
        let mut existing_same = false;
        for c in chars.iter_mut() {
            if let Some((base, tone, upper)) = decompose_vowel(*c) {
                if tone == new_tone {
                    existing_same = true;
                }
                if tone != Tone::None {
                    *c = compose_vowel(base, Tone::None, upper);
                }
            }
        }
        // Double-pressing the same tone key (`ss`, `ff`, `rr`, `xx`, `jj`) undoes the tone
        // and emits the literal key (e.g., `cas` + `s` -> `cas`, `pas` + `s` + `s` -> `pass`).
        // Do not skip Smart Restore when an uppercase letter forms a camelCase identifier (e.g., `useState`).
        if existing_same {
            let is_camel =
                ch.is_ascii_uppercase() && self.raw_ascii.chars().any(|c| c.is_ascii_lowercase());
            chars.push(ch);
            self.reverted_raw = true;
            if !is_camel {
                *skip_smart_restore = true;
            }
            return true;
        }
        if let Some((base, _, upper)) = decompose_vowel(chars[target_idx]) {
            chars[target_idx] = compose_vowel(base, new_tone, upper);
            return true;
        }
        false
    }

    /// Auto-complete `ưo` + trailing vowel/coda (`c, n, m, p, t, i, u`) -> `ươ`
    /// so single-`w` typing (`dduwocj` -> `được`, `nguwoif` -> `người`, `truwongf` -> `trường`) works seamlessly.
    fn auto_upgrade_uo_with_coda(&self, chars: &mut [char]) {
        if chars.len() < 3 {
            return;
        }
        let vowels = find_vowel_nucleus_indices(chars);
        if vowels.len() >= 2 {
            let i0 = vowels[0];
            let i1 = vowels[1];
            if i1 == i0 + 1 && i1 + 1 < chars.len() {
                if let (Some((VowelBase::UHorn, _, _)), Some((VowelBase::O, t1, u1))) =
                    (decompose_vowel(chars[i0]), decompose_vowel(chars[i1]))
                {
                    chars[i1] = compose_vowel(VowelBase::OHorn, t1, u1);
                }
            }
        }
    }

    fn remove_tone(&self, chars: &mut [char]) -> bool {
        let mut removed = false;
        for ch in chars.iter_mut() {
            if let Some((base, tone, upper)) = decompose_vowel(*ch) {
                if tone != Tone::None {
                    *ch = compose_vowel(base, Tone::None, upper);
                    removed = true;
                }
            }
        }
        removed
    }

    fn relocate_existing_tone(&self, chars: &mut [char]) {
        let mut active_tone = Tone::None;
        for ch in chars.iter_mut() {
            if let Some((base, tone, upper)) = decompose_vowel(*ch) {
                if tone != Tone::None {
                    active_tone = tone;
                    *ch = compose_vowel(base, Tone::None, upper);
                }
            }
        }
        if active_tone != Tone::None {
            if let Some(target_idx) = select_tone_target(chars, self.config.tone_placement) {
                if let Some((base, _, upper)) = decompose_vowel(chars[target_idx]) {
                    chars[target_idx] = compose_vowel(base, active_tone, upper);
                }
            }
        }
    }
}

/// Đổi "ươ" đứng cuối từ thành "uơ" (giữ nguyên dấu thanh trên "ơ").
fn unhorn_open_uo(word: String) -> String {
    let mut chars: Vec<char> = word.chars().collect();
    let len = chars.len();
    if len < 2 || !"ơớờởỡợƠỚỜỞỠỢ".contains(chars[len - 1]) {
        return word;
    }
    chars[len - 2] = match chars[len - 2] {
        'ư' => 'u',
        'Ư' => 'U',
        _ => return word,
    };
    chars.into_iter().collect()
}

/// Phần sau nguyên âm chính có thể thuộc cùng một âm tiết: bán nguyên âm rồi phụ âm cuối.
fn is_rhyme_tail(tail: &[char]) -> bool {
    let coda: String = tail
        .iter()
        .skip_while(|&&c| is_vietnamese_vowel(c))
        .map(char::to_ascii_lowercase)
        .collect();
    matches!(
        coda.as_str(),
        "" | "c" | "ch" | "k" | "m" | "n" | "ng" | "nh" | "p" | "t"
    )
}

fn is_recallable_separator(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::Space
            | KeyCode::Char(',' | '.' | ';' | '!' | '?' | ':' | '-' | '(' | ')' | '"' | '\'')
    )
}

/// Từ mượn bị trả về chữ thô ngay giữa chừng (`canx` = "cãn" rồi `i` → "canxi"): xóa chữ cuối chỉ
/// được mất đúng chữ đó, không dựng lại tiếng Việt.
const DELETES_LITERALLY: [&str; 6] = ["canxi", "natri", "urani", "mangan", "vonfram", "pascan"];

/// `cc`→`ch`… ở đầu từ; `nn`→`ng` cả sau nguyên âm.
fn quick_double(rendered: &str, ch: char) -> Option<char> {
    let mut back = rendered.chars().rev();
    let last = back.next()?.to_ascii_lowercase();
    if last != ch.to_ascii_lowercase() {
        return None;
    }
    let at_onset = back
        .next()
        .map_or(true, |c| last == 'n' && is_vietnamese_vowel(c));
    let second = match last {
        'c' | 'k' | 'p' | 't' => 'h',
        'g' => 'i',
        'q' => 'u',
        'n' => 'g',
        _ => return None,
    };
    at_onset.then(|| match ch.is_ascii_uppercase() {
        true => second.to_ascii_uppercase(),
        false => second,
    })
}

/// Phím đầu là `f`/`j`/`w` và phím kế là nguyên âm: đổi thành `ph`/`gi`/`qu`, giữ kiểu hoa.
fn quick_onset(raw: &str, next: char) -> Option<String> {
    if !is_vietnamese_vowel(next) {
        return None;
    }
    let onset = match raw {
        "f" => "ph",
        "F" => "Ph",
        "j" => "gi",
        "J" => "Gi",
        "w" => "qu",
        "W" => "Qu",
        _ => return None,
    };
    Some(onset.to_owned())
}

/// `g`/`h`/`k` cuối từ → `ng`/`nh`/`ch`, CHỈ khi kết quả là âm tiết Việt còn bản gõ thì không.
fn quick_coda(word: &str) -> Option<String> {
    if is_valid_vietnamese_syllable(word) {
        return None;
    }
    let mut chars: Vec<char> = word.chars().collect();
    let last = chars.pop()?;
    if !chars.last().copied().is_some_and(is_vietnamese_vowel) {
        return None;
    }
    let full = match last {
        'g' => "ng",
        'h' => "nh",
        'k' => "ch",
        _ => return None,
    };
    let candidate = chars.into_iter().chain(full.chars()).collect::<String>();
    is_valid_vietnamese_syllable(&candidate).then_some(candidate)
}

/// Chuỗi phím gõ lại được đúng chữ đang hiện (dấu thanh gõ sau cùng).
fn keys_for(text: &str, method: InputMethod) -> String {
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
