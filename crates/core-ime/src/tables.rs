// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Vietnamese vowel, diacritic, tone tables, and orthographic tone placement rules.

use ime_protocol::TonePlacement;

/// 6 Vietnamese tones (including level / ngang).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Tone {
    None = 0,
    Acute = 1, // sắc
    Grave = 2, // huyền
    Hook = 3,  // hỏi
    Tilde = 4, // ngã
    Dot = 5,   // nặng
}

/// 12 Vietnamese vowel bases (including modified vowels `ă, â, ê, ô, ơ, ư`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum VowelBase {
    A = 0,
    ABreve = 1, // ă
    ACirc = 2,  // â
    E = 3,
    ECirc = 4, // ê
    I = 5,
    O = 6,
    OCirc = 7, // ô
    OHorn = 8, // ơ
    U = 9,
    UHorn = 10, // ư
    Y = 11,
}

impl VowelBase {
    #[must_use]
    pub const fn has_diacritic(self) -> bool {
        matches!(
            self,
            Self::ABreve | Self::ACirc | Self::ECirc | Self::OCirc | Self::OHorn | Self::UHorn
        )
    }

    #[must_use]
    pub const fn to_ascii_lower(self) -> char {
        match self {
            Self::A | Self::ABreve | Self::ACirc => 'a',
            Self::E | Self::ECirc => 'e',
            Self::I => 'i',
            Self::O | Self::OCirc | Self::OHorn => 'o',
            Self::U | Self::UHorn => 'u',
            Self::Y => 'y',
        }
    }
}

/// Lowercase 12×6 vowel-tone matrix: `[VowelBase][Tone]`.
const VOWEL_LOWER: [[char; 6]; 12] = [
    ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
    ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
    ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
    ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
    ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
    ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
    ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
    ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
    ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
    ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
    ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
    ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
];

/// Uppercase 12×6 vowel-tone matrix: `[VowelBase][Tone]`.
const VOWEL_UPPER: [[char; 6]; 12] = [
    ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
    ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
    ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
    ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
    ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
    ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
    ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
    ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
    ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
    ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
    ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
    ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
];

/// Decompose a character into `(VowelBase, Tone, is_upper)` if it is a Vietnamese vowel.
#[must_use]
pub fn decompose_vowel(ch: char) -> Option<(VowelBase, Tone, bool)> {
    const BASES: [VowelBase; 12] = [
        VowelBase::A,
        VowelBase::ABreve,
        VowelBase::ACirc,
        VowelBase::E,
        VowelBase::ECirc,
        VowelBase::I,
        VowelBase::O,
        VowelBase::OCirc,
        VowelBase::OHorn,
        VowelBase::U,
        VowelBase::UHorn,
        VowelBase::Y,
    ];
    const TONES: [Tone; 6] = [
        Tone::None,
        Tone::Acute,
        Tone::Grave,
        Tone::Hook,
        Tone::Tilde,
        Tone::Dot,
    ];
    for (bi, &base) in BASES.iter().enumerate() {
        for (ti, &tone) in TONES.iter().enumerate() {
            if VOWEL_LOWER[bi][ti] == ch {
                return Some((base, tone, false));
            }
            if VOWEL_UPPER[bi][ti] == ch {
                return Some((base, tone, true));
            }
        }
    }
    None
}

/// Compose `(VowelBase, Tone, is_upper)` back into a single precomposed NFC character.
#[must_use]
pub const fn compose_vowel(base: VowelBase, tone: Tone, is_upper: bool) -> char {
    if is_upper {
        VOWEL_UPPER[base as usize][tone as usize]
    } else {
        VOWEL_LOWER[base as usize][tone as usize]
    }
}

/// Toggle `d`/`D` <-> `đ`/`Đ`.
#[must_use]
pub const fn toggle_d_stroke(ch: char) -> Option<char> {
    match ch {
        'd' => Some('đ'),
        'D' => Some('Đ'),
        'đ' => Some('d'),
        'Đ' => Some('D'),
        _ => None,
    }
}

#[must_use]
pub fn is_vietnamese_vowel(ch: char) -> bool {
    decompose_vowel(ch).is_some()
}

/// Fast, zero-table alphabetic check for ASCII + Vietnamese letters (avoids pulling ~100KB std Unicode tables).
#[inline]
#[must_use]
pub fn is_vn_alpha(ch: char) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, 'đ' | 'Đ') || decompose_vowel(ch).is_some()
}

/// Fast, zero-table uppercase check for ASCII + Vietnamese letters.
#[inline]
#[must_use]
pub fn is_vn_upper(ch: char) -> bool {
    ch.is_ascii_uppercase() || ch == 'Đ' || decompose_vowel(ch).is_some_and(|(_, _, u)| u)
}

/// Fast, zero-table lowercase conversion for ASCII + Vietnamese letters.
#[inline]
#[must_use]
pub fn vn_to_lower_char(ch: char) -> char {
    if ch.is_ascii() {
        ch.to_ascii_lowercase()
    } else if ch == 'Đ' {
        'đ'
    } else if let Some((b, t, true)) = decompose_vowel(ch) {
        compose_vowel(b, t, false)
    } else {
        ch
    }
}

/// Fast, zero-table uppercase conversion for ASCII + Vietnamese letters.
#[inline]
#[must_use]
pub fn vn_to_upper_char(ch: char) -> char {
    if ch.is_ascii() {
        ch.to_ascii_uppercase()
    } else if ch == 'đ' {
        'Đ'
    } else if let Some((b, t, false)) = decompose_vowel(ch) {
        compose_vowel(b, t, true)
    } else {
        ch
    }
}

#[must_use]
pub fn vn_to_lower(s: &str) -> String {
    s.chars().map(vn_to_lower_char).collect()
}

#[must_use]
pub fn vn_to_upper(s: &str) -> String {
    s.chars().map(vn_to_upper_char).collect()
}

/// Find the indices of nucleus vowels in `chars`, accurately handling `qu` and `gi` onsets.
///
/// Examples:
/// - `"qua"` -> `qu` is onset, nucleus is `['a']` (index 2) -> `quả`, `quá`.
/// - `"gia"` -> `gi` is onset, nucleus is `['a']` (index 2) -> `giá`, `già`.
/// - `"gi"` / `"gin"` -> no vowel after `i`, so `i` IS the nucleus (index 1) -> `gì`, `gìn`.
/// - `"quy"` -> `qu` is onset, nucleus is `['y']` (index 2) -> `quý`.
/// - `"quyen"` -> `qu` is onset, nucleus is `['y', 'e']` (indices 2, 3) -> `quyển`.
#[must_use]
pub fn find_vowel_nucleus_indices(chars: &[char]) -> Vec<usize> {
    let mut raw: Vec<usize> = chars
        .iter()
        .enumerate()
        .filter_map(|(idx, &ch)| is_vietnamese_vowel(ch).then_some(idx))
        .collect();

    if raw.len() >= 2 {
        let first_idx = raw[0];
        let prev_is_q = first_idx > 0 && chars[first_idx - 1].eq_ignore_ascii_case(&'q');
        let prev_is_g = first_idx > 0 && chars[first_idx - 1].eq_ignore_ascii_case(&'g');
        if let Some((base, _, _)) = decompose_vowel(chars[first_idx]) {
            let u_after_q = prev_is_q && base == VowelBase::U;
            let i_after_g = prev_is_g && base == VowelBase::I;
            if (u_after_q || i_after_g) && raw[1] == first_idx + 1 {
                raw.remove(0);
            }
        }
    }

    raw
}

/// Select the target vowel index for tone placement according to Vietnamese orthography
/// and the user's `TonePlacement` (`Modern` `hòa/thúy` vs `Classic` `hoà/thuý`).
#[must_use]
pub fn select_tone_target(chars: &[char], placement: TonePlacement) -> Option<usize> {
    let vowels = find_vowel_nucleus_indices(chars);
    if vowels.is_empty() {
        return None;
    }
    if vowels.len() == 1 {
        return Some(vowels[0]);
    }

    // Rule 1: If any vowel in the nucleus carries a hat/horn/breve (`ê, ơ, ô, ă, â, ư`),
    // prefer it (for `ươ` pair, Vietnamese places the tone on `ơ`; for `uyê`/`iêu`/`ươi`, picks `ê`/`ơ`).
    if vowels.len() >= 2 {
        for pair in vowels.windows(2) {
            let b0 = decompose_vowel(chars[pair[0]]).map(|(b, _, _)| b);
            let b1 = decompose_vowel(chars[pair[1]]).map(|(b, _, _)| b);
            if b0 == Some(VowelBase::UHorn) && b1 == Some(VowelBase::OHorn) {
                return Some(pair[1]);
            }
        }
        if let Some(&diacritic_idx) = vowels
            .iter()
            .rev()
            .find(|&&idx| decompose_vowel(chars[idx]).is_some_and(|(b, _, _)| b.has_diacritic()))
        {
            return Some(diacritic_idx);
        }
    }

    // Rule 2: Triphthong (3 vowels like `oai`, `uyê`, `ươi`, `iêu`) -> middle vowel.
    if vowels.len() >= 3 {
        return Some(vowels[1]);
    }

    // Rule 3: Diphthong (2 plain vowels):
    // If there is a final consonant after the 2nd vowel (closed syllable, e.g., `hoàn`, `toán`, `tiến`, `tuấn`),
    // tone ALWAYS goes on the 2nd vowel.
    let last_vowel_idx = vowels[vowels.len() - 1];
    let has_coda = last_vowel_idx + 1 < chars.len();
    if has_coda {
        return Some(vowels[1]);
    }

    // Open diphthong (`oa`, `oe`, `uy` vs `ai`, `ao`, `au`, `ay`, `eo`, `ia`, `iu`, `oi`, `ua`, `ui`, `ưu`):
    let a0 = decompose_vowel(chars[vowels[0]]).map(|(b, _, _)| b.to_ascii_lower());
    let a1 = decompose_vowel(chars[vowels[1]]).map(|(b, _, _)| b.to_ascii_lower());
    let is_oa_oe_uy = matches!(
        (a0, a1),
        (Some('o'), Some('a' | 'e')) | (Some('u'), Some('y'))
    );
    if is_oa_oe_uy {
        return match placement {
            TonePlacement::Modern => Some(vowels[1]), // hòa, khỏe, thúy
            TonePlacement::Classic => Some(vowels[0]), // hoà, khoẻ, thuý
        };
    }

    // Other open diphthongs (`mái`, `sáo`, `bàu`, `túi`, `mùa`, `kìa`) -> 1st vowel.
    Some(vowels[0])
}
