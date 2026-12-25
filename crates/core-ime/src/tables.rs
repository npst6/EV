// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Bảng nguyên âm, dấu phụ, thanh điệu và quy tắc đặt dấu chính tả tiếng Việt.

use ime_protocol::TonePlacement;

/// 6 thanh điệu tiếng Việt (kể cả thanh ngang).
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

/// 12 nguyên âm gốc tiếng Việt (gồm cả nguyên âm có mũ/móc `ă, â, ê, ô, ơ, ư`).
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
    /// Trả về `true` nếu nguyên âm đã mang mũ, trăng hoặc móc (`ă, â, ê, ô, ơ, ư`).
    #[must_use]
    pub const fn has_diacritic(self) -> bool {
        matches!(
            self,
            Self::ABreve | Self::ACirc | Self::ECirc | Self::OCirc | Self::OHorn | Self::UHorn
        )
    }

    /// Quy nguyên âm về chữ cái ASCII thường không dấu tương ứng (`a, e, i, o, u, y`).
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

/// Ma trận 12×6 nguyên âm thường theo `[VowelBase][Tone]`.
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

/// Ma trận 12×6 nguyên âm hoa theo `[VowelBase][Tone]`.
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

/// Tách một ký tự nguyên âm tiếng Việt thành `(VowelBase, Tone, is_upper)`.
#[must_use]
pub fn decompose_vowel(ch: char) -> Option<(VowelBase, Tone, bool)> {
    // Đường đi nhanh O(1) cho mọi ký tự ASCII: phụ âm ASCII chiếm phần lớn phím gõ nên
    // trả `None` ngay mà không phải quét tuyến tính 72 mục trong bảng nguyên âm.
    if ch.is_ascii() {
        return match ch {
            'a' => Some((VowelBase::A, Tone::None, false)),
            'A' => Some((VowelBase::A, Tone::None, true)),
            'e' => Some((VowelBase::E, Tone::None, false)),
            'E' => Some((VowelBase::E, Tone::None, true)),
            'i' => Some((VowelBase::I, Tone::None, false)),
            'I' => Some((VowelBase::I, Tone::None, true)),
            'o' => Some((VowelBase::O, Tone::None, false)),
            'O' => Some((VowelBase::O, Tone::None, true)),
            'u' => Some((VowelBase::U, Tone::None, false)),
            'U' => Some((VowelBase::U, Tone::None, true)),
            'y' => Some((VowelBase::Y, Tone::None, false)),
            'Y' => Some((VowelBase::Y, Tone::None, true)),
            _ => None,
        };
    }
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

/// Ghép `(VowelBase, Tone, is_upper)` lại thành một ký tự Unicode dựng sẵn (NFC).
#[must_use]
pub const fn compose_vowel(base: VowelBase, tone: Tone, is_upper: bool) -> char {
    if is_upper {
        VOWEL_UPPER[base as usize][tone as usize]
    } else {
        VOWEL_LOWER[base as usize][tone as usize]
    }
}

/// Đảo qua lại giữa `d`/`D` và `đ`/`Đ`.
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

/// Kiểm tra ký tự có phải nguyên âm tiếng Việt hay không.
#[must_use]
pub fn is_vietnamese_vowel(ch: char) -> bool {
    decompose_vowel(ch).is_some()
}

/// Kiểm tra nhanh chữ cái ASCII + tiếng Việt không cần kéo bảng Unicode lớn (~100 KB của `std`).
#[inline]
#[must_use]
pub fn is_vn_alpha(ch: char) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, 'đ' | 'Đ') || decompose_vowel(ch).is_some()
}

/// Kiểm tra nhanh chữ hoa cho ASCII + tiếng Việt.
#[inline]
#[must_use]
pub fn is_vn_upper(ch: char) -> bool {
    ch.is_ascii_uppercase() || ch == 'Đ' || decompose_vowel(ch).is_some_and(|(_, _, u)| u)
}

/// Chuyển nhanh một ký tự ASCII / tiếng Việt sang chữ thường.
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

/// Chuyển nhanh một ký tự ASCII / tiếng Việt sang chữ hoa.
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

/// Chuyển cả chuỗi tiếng Việt sang chữ thường.
#[must_use]
pub fn vn_to_lower(s: &str) -> String {
    s.chars().map(vn_to_lower_char).collect()
}

/// Chuyển cả chuỗi tiếng Việt sang chữ hoa.
#[must_use]
pub fn vn_to_upper(s: &str) -> String {
    s.chars().map(vn_to_upper_char).collect()
}

/// Tìm vị trí các nguyên âm chính trong `chars`, xử lý đúng phụ âm đầu `qu` và `gi`.
///
/// Ví dụ: `"qua"` → `['a']`, `"gia"` → `['a']`, `"gì"` → `['i']`, `"quý"` → `['y']`, `"quyển"` → `['y', 'e']`.
#[must_use]
pub fn find_vowel_nucleus_indices(chars: &[char]) -> Vec<usize> {
    let mut raw: Vec<usize> = chars
        .iter()
        .enumerate()
        .filter_map(|(idx, &ch)| is_vietnamese_vowel(ch).then_some(idx))
        .collect();

    if raw.len() >= 2 {
        let first_idx = raw[0];
        let prev_is_q = first_idx == 1 && chars[0].eq_ignore_ascii_case(&'q');
        // Chỉ coi `gi` là phụ âm đầu khi `g` đứng đầu âm tiết (`first_idx == 1`),
        // tránh nhầm `ngiax` (gõ thiếu `h` của `nghĩa`) thành phụ âm `gi`.
        let prev_is_g = first_idx == 1 && chars[0].eq_ignore_ascii_case(&'g');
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

/// Chọn chỉ số nguyên âm nhận dấu thanh theo quy tắc chính tả tiếng Việt
/// và tùy chọn `TonePlacement` (`Modern` kiểu mới `hoà/thuý` hay `Classic` kiểu cũ `hòa/thúy`).
#[must_use]
pub fn select_tone_target(chars: &[char], placement: TonePlacement) -> Option<usize> {
    let vowels = find_vowel_nucleus_indices(chars);
    if vowels.is_empty() {
        return None;
    }
    if vowels.len() == 1 {
        return Some(vowels[0]);
    }

    // Luật 1: ưu tiên nguyên âm đã mang mũ/móc/trăng (`ê, ơ, ô, ă, â, ư`); cặp `ươ` luôn đặt dấu lên `ơ`.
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

    // Luật 2: nguyên âm ba (`oai`, `uyê`, `ươi`, `iêu`) → đặt dấu vào nguyên âm giữa.
    if vowels.len() >= 3 {
        return Some(vowels[1]);
    }

    // Luật 3: nguyên âm đôi có phụ âm cuối (âm tiết khép như `hoàn`, `toán`, `tiến`) → luôn đặt vào nguyên âm thứ hai.
    let &last_vowel_idx = vowels.last()?;
    let has_coda = last_vowel_idx + 1 < chars.len();
    if has_coda {
        return Some(vowels[1]);
    }

    // Nguyên âm đôi mở (`oa`, `oe`, `uy` so với `ai`, `ao`, `au`, `ay`, `eo`, `ia`, `iu`, `oi`, `ua`, `ui`, `ưu`):
    let a0 = decompose_vowel(chars[vowels[0]]).map(|(b, _, _)| b.to_ascii_lower());
    let a1 = decompose_vowel(chars[vowels[1]]).map(|(b, _, _)| b.to_ascii_lower());
    let is_oa_oe_uy = matches!(
        (a0, a1),
        (Some('o'), Some('a' | 'e')) | (Some('u'), Some('y'))
    );
    if is_oa_oe_uy {
        return match placement {
            TonePlacement::Modern => Some(vowels[1]), // hoà, khoẻ, thuý
            TonePlacement::Classic => Some(vowels[0]), // hòa, khỏe, thúy
        };
    }

    // Các vần mở còn lại (`mái`, `sáo`, `bàu`, `túi`, `mùa`, `kìa`) → đặt dấu vào nguyên âm thứ nhất.
    Some(vowels[0])
}
