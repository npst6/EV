// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Quy tắc biến đổi dấu và nguyên âm (Telex / VNI / VIQR) cùng các hàm tiện ích gõ nhanh.

use super::*;

/// Vị trí trong câu, cho tính năng viết hoa đầu câu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sentence {
    Inside,
    /// Vừa gõ `. ! ?`: phải có cách / Enter mới tính là hết câu (`google.com`).
    Ended,
    Ready,
}

impl Sentence {
    pub(super) fn after(self, key: KeyCode) -> Self {
        match key {
            KeyCode::Char('.' | '!' | '?') => Self::Ended,
            KeyCode::Enter => Self::Ready,
            KeyCode::Space if self != Self::Inside => Self::Ready,
            _ => Self::Inside,
        }
    }
}

impl EnViEngine {
    /// Cho phép đặt dấu thanh sau khi hoàn tác `oo` riêng cho các âm tiết Việt hợp lệ `ooc`
    /// (`soóc`, `moóc`, `boóc`) và `oong` (`goòng`, `boóng`), không ảnh hưởng từ Anh (`roof`, `cool`, `soon`).
    pub(super) fn try_apply_double_o_vietnamese_tone(&mut self, ch: char) -> bool {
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

    /// Áp dụng quy tắc biến đổi Telex / VNI / VIQR của phím `ch` lên `self.rendered`.
    /// Trả về `true` nếu `ch` đã được tiêu thụ làm phím dấu mũ/móc hoặc thanh điệu.
    pub(super) fn apply_key_to_rendered(
        &mut self,
        ch: char,
        skip_smart_restore: &mut bool,
    ) -> bool {
        let mut chars: Vec<char> = self.rendered.chars().collect();
        if chars.is_empty() {
            // Telex mở rộng: `w` đứng đầu thành `ư` (khi bật), `[` → `ơ`, `]` → `ư`.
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

    /// Tự hoàn thiện `ưo` + nguyên âm/âm cuối (`c, n, m, p, t, i, u`) → `ươ`
    /// để gõ 1 phím `w` (`dduwocj` → `được`, `nguwoif` → `người`, `truwongf` → `trường`) luôn mượt.
    pub(super) fn auto_upgrade_uo_with_coda(&self, chars: &mut [char]) {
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

    pub(super) fn relocate_existing_tone(&self, chars: &mut [char]) {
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

/// Kiểm tra chuỗi ASCII có cặp phím dấu đôi (`ff`, `rr`, `ss`, `xx`, `jj`) đứng ngay trước nguyên âm
/// tiếng Anh hay không (vd `buffer`, `error`, `coffee`, `message`, `sorry`, `worry`, `issue`).
pub(super) fn has_english_double_tone_key_before_vowel(raw: &str) -> bool {
    let b = raw.as_bytes();
    b.windows(3).any(|w| {
        let c0 = w[0].to_ascii_lowercase();
        let c1 = w[1].to_ascii_lowercase();
        let c2 = w[2].to_ascii_lowercase();
        c0 == c1
            && matches!(c0, b'f' | b'r' | b's' | b'x' | b'j')
            && matches!(c2, b'a' | b'e' | b'i' | b'o' | b'u' | b'y')
    })
}

/// Đổi "ươ" đứng cuối từ thành "uơ" (giữ nguyên dấu thanh trên "ơ").
pub(super) fn unhorn_open_uo(word: String) -> String {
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

pub(super) fn is_recallable_separator(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::Space
            | KeyCode::Char(',' | '.' | ';' | '!' | '?' | ':' | '-' | '(' | ')' | '"' | '\'')
    )
}

/// `cc`→`ch`… ở đầu từ; `nn`→`ng` cả sau nguyên âm.
pub(super) fn quick_double(rendered: &str, ch: char) -> Option<char> {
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
/// Riêng `j` + `i` chỉ đổi thành `g` (vì phím `i` kế tiếp sẽ tự ghép thành `gi`, tránh ra `gii`).
pub(super) fn quick_onset(raw: &str, next: char) -> Option<String> {
    if !is_vietnamese_vowel(next) {
        return None;
    }
    let all_caps = next.is_ascii_uppercase();
    let next_is_i = next.eq_ignore_ascii_case(&'i');
    let onset = match raw {
        "f" => "ph",
        "F" => {
            if all_caps {
                "PH"
            } else {
                "Ph"
            }
        }
        "j" if next_is_i => "g",
        "J" if next_is_i => "G",
        "j" => "gi",
        "J" => {
            if all_caps {
                "GI"
            } else {
                "Gi"
            }
        }
        "w" => "qu",
        "W" => {
            if all_caps {
                "QU"
            } else {
                "Qu"
            }
        }
        _ => return None,
    };
    Some(onset.to_owned())
}

/// `g`/`h`/`k` cuối từ → `ng`/`nh`/`ch`, CHỈ khi kết quả là âm tiết Việt còn bản gõ thì không.
pub(super) fn quick_coda(word: &str) -> Option<String> {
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

/// Kiểm tra từ đang gõ có tiềm năng hoàn thành bằng `quick_coda` sau khi thêm dấu thanh hay không
/// (ví dụ `cak` chưa có dấu nên `cach` chưa hợp lệ, nhưng sắp gõ `s`/`j` thành `cách`/`cạch`).
pub(super) fn has_quick_coda_potential(word: &str) -> bool {
    if quick_coda(word).is_some() {
        return true;
    }
    let mut chars: Vec<char> = word.chars().collect();
    let Some(last) = chars.pop() else {
        return false;
    };
    if last != 'k' {
        return false;
    }
    let Some(&v) = chars.last() else {
        return false;
    };
    let Some((base, Tone::None, upper)) = decompose_vowel(v) else {
        return false;
    };
    for tone in [Tone::Acute, Tone::Dot] {
        let mut trial = chars.clone();
        if let Some(slot) = trial.last_mut() {
            *slot = compose_vowel(base, tone, upper);
        }
        let candidate: String = trial.into_iter().chain("ch".chars()).collect();
        if is_valid_vietnamese_syllable(&candidate) {
            return true;
        }
    }
    false
}
