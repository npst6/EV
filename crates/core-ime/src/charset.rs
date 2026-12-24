// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Zero-dependency Vietnamese legacy charset converter (Unicode NFC/NFD <-> TCVN3 / VNI Windows)
//! for legacy documents, CAD, Photoshop, and Corel workflows.

use crate::tables::{compose_vowel, decompose_vowel, Tone, VowelBase};

/// Normalize macOS/PDF Unicode NFD Vietnamese combining sequences (e.g. `a` + `\u{0301}` -> `á`)
/// into precomposed NFC so clipboard conversion never drops decomposed diacritics.
#[must_use]
pub fn normalize_vietnamese_nfd_to_nfc(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut pending: Option<char> = None;

    for ch in input.chars() {
        let combining = match ch {
            '\u{0300}' => Some((None, Some(Tone::Grave))),
            '\u{0301}' => Some((None, Some(Tone::Acute))),
            '\u{0303}' => Some((None, Some(Tone::Tilde))),
            '\u{0309}' => Some((None, Some(Tone::Hook))),
            '\u{0323}' => Some((None, Some(Tone::Dot))),
            '\u{0302}' => Some((Some('c'), None)), // circumflex ^
            '\u{0306}' => Some((Some('b'), None)), // breve ˘
            '\u{031B}' => Some((Some('h'), None)), // horn ̛
            _ => None,
        };
        if let (Some(prev), Some((shape, tone_opt))) = (pending, combining) {
            if let Some((base, cur_tone, upper)) = decompose_vowel(prev) {
                let next_base = match (base, shape) {
                    (VowelBase::A, Some('c')) => VowelBase::ACirc,
                    (VowelBase::A, Some('b')) => VowelBase::ABreve,
                    (VowelBase::E, Some('c')) => VowelBase::ECirc,
                    (VowelBase::O, Some('c')) => VowelBase::OCirc,
                    (VowelBase::O, Some('h')) => VowelBase::OHorn,
                    (VowelBase::U, Some('h')) => VowelBase::UHorn,
                    _ => base,
                };
                let next_tone = tone_opt.unwrap_or(cur_tone);
                pending = Some(compose_vowel(next_base, next_tone, upper));
                continue;
            }
        }
        if let Some(prev) = pending.replace(ch) {
            out.push(prev);
        }
    }
    if let Some(last) = pending {
        out.push(last);
    }
    out
}

/// Mapping pairs `(unicode_char, tcvn3_codepoint)` for Vietnamese vowels & `đ`/`Đ`.
/// Note: TCVN3 (ABC) encodes uppercase diacritic letters using its standard uppercase codepoints
/// (`Ă=0xA1, Â=0xA2, Ê=0xA3, Ô=0xA4, Ơ=0xA5, Ư=0xA6, Đ=0xA7`) and maps toned uppercase vowels
/// cleanly onto their TCVN3 equivalents so uppercase headings never leave raw Unicode artifacts.
const TCVN3_TABLE: [(char, char); 73] = [
    ('Ă', '\u{00A1}'),
    ('Â', '\u{00A2}'),
    ('Ê', '\u{00A3}'),
    ('Ô', '\u{00A4}'),
    ('Ơ', '\u{00A5}'),
    ('Ư', '\u{00A6}'),
    ('Đ', '\u{00A7}'),
    ('à', '\u{00B5}'),
    ('ả', '\u{00B6}'),
    ('ã', '\u{00B7}'),
    ('á', '\u{00B8}'),
    ('ạ', '\u{00B9}'),
    ('ă', '\u{00A8}'),
    ('ằ', '\u{00BB}'),
    ('ẳ', '\u{00BC}'),
    ('ẵ', '\u{00BD}'),
    ('ắ', '\u{00BE}'),
    ('ặ', '\u{00C6}'),
    ('â', '\u{00A9}'),
    ('ầ', '\u{00C7}'),
    ('ẩ', '\u{00C8}'),
    ('ẫ', '\u{00C9}'),
    ('ấ', '\u{00CA}'),
    ('ậ', '\u{00CB}'),
    ('đ', '\u{00AE}'),
    ('è', '\u{00CC}'),
    ('ẻ', '\u{00CE}'),
    ('ẽ', '\u{00CF}'),
    ('é', '\u{00D0}'),
    ('ẹ', '\u{00D1}'),
    ('ê', '\u{00AA}'),
    ('ề', '\u{00D2}'),
    ('ể', '\u{00D3}'),
    ('ễ', '\u{00D4}'),
    ('ế', '\u{00D5}'),
    ('ệ', '\u{00D6}'),
    ('ì', '\u{00D7}'),
    ('ỉ', '\u{00D8}'),
    ('ĩ', '\u{00DC}'),
    ('í', '\u{00DD}'),
    ('ị', '\u{00DE}'),
    ('ò', '\u{00DF}'),
    ('ỏ', '\u{00E1}'),
    ('õ', '\u{00E2}'),
    ('ó', '\u{00E3}'),
    ('ọ', '\u{00E4}'),
    ('ô', '\u{00AB}'),
    ('ồ', '\u{00E5}'),
    ('ổ', '\u{00E6}'),
    ('ỗ', '\u{00E7}'),
    ('ố', '\u{00E8}'),
    ('ộ', '\u{00E9}'),
    ('ơ', '\u{00AC}'),
    ('ờ', '\u{00EA}'),
    ('ở', '\u{00EB}'),
    ('ỡ', '\u{00EC}'),
    ('ớ', '\u{00ED}'),
    ('ợ', '\u{00EE}'),
    ('ù', '\u{00EF}'),
    ('ủ', '\u{00F1}'),
    ('ũ', '\u{00F2}'),
    ('ú', '\u{00F3}'),
    ('ụ', '\u{00F4}'),
    ('ư', '\u{00AD}'),
    ('ừ', '\u{00F5}'),
    ('ử', '\u{00F6}'),
    ('ữ', '\u{00F7}'),
    ('ứ', '\u{00F8}'),
    ('ự', '\u{00F9}'),
    ('ỳ', '\u{00FA}'),
    ('ỷ', '\u{00FB}'),
    ('ỹ', '\u{00FC}'),
    ('ý', '\u{00FD}'),
];

/// Convert Unicode (NFC or NFD) Vietnamese text into TCVN3 (ABC) codepoints,
/// including uppercase Vietnamese headings.
#[must_use]
pub fn unicode_to_tcvn3(input: &str) -> String {
    let nfc = normalize_vietnamese_nfd_to_nfc(input);
    let mut out = String::with_capacity(nfc.len());
    for ch in nfc.chars() {
        if let Some((_, tcvn)) = TCVN3_TABLE.iter().find(|&&(u, _)| u == ch) {
            out.push(*tcvn);
        } else if let Some((base, tone, true)) = decompose_vowel(ch) {
            let lower = compose_vowel(base, tone, false);
            if let Some((_, tcvn)) = TCVN3_TABLE.iter().find(|&&(u, _)| u == lower) {
                out.push(*tcvn);
            } else {
                out.push(ch);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Convert TCVN3 (ABC) codepoints back into standard Unicode UTF-8 Vietnamese text.
#[must_use]
pub fn tcvn3_to_unicode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if let Some((uni, _)) = TCVN3_TABLE.iter().find(|&&(_, t)| t == ch) {
            out.push(*uni);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Full VNI Windows encoding for all 12 Vietnamese vowels x 6 tones x upper/lower + `đ`/`Đ`.
fn vni_windows_for_char(ch: char) -> Option<&'static str> {
    if ch == 'đ' {
        return Some("\u{00F1}");
    }
    if ch == 'Đ' {
        return Some("\u{00D1}");
    }
    let (base, tone, upper) = decompose_vowel(ch)?;
    let s = match (upper, base, tone) {
        // Plain vowels with tone
        (false, VowelBase::A, Tone::Acute) => "a\u{00F9}",
        (false, VowelBase::A, Tone::Grave) => "a\u{00F8}",
        (false, VowelBase::A, Tone::Hook) => "a\u{00FB}",
        (false, VowelBase::A, Tone::Tilde) => "a\u{00F5}",
        (false, VowelBase::A, Tone::Dot) => "a\u{00EF}",
        (true, VowelBase::A, Tone::Acute) => "A\u{00D9}",
        (true, VowelBase::A, Tone::Grave) => "A\u{00D8}",
        (true, VowelBase::A, Tone::Hook) => "A\u{00DB}",
        (true, VowelBase::A, Tone::Tilde) => "A\u{00D5}",
        (true, VowelBase::A, Tone::Dot) => "A\u{00CF}",
        // ă
        (false, VowelBase::ABreve, Tone::None) => "a\u{00EA}",
        (false, VowelBase::ABreve, Tone::Acute) => "a\u{00E9}",
        (false, VowelBase::ABreve, Tone::Grave) => "a\u{00E8}",
        (false, VowelBase::ABreve, Tone::Hook) => "a\u{00FA}",
        (false, VowelBase::ABreve, Tone::Tilde) => "a\u{00FC}",
        (false, VowelBase::ABreve, Tone::Dot) => "a\u{00EB}",
        (true, VowelBase::ABreve, Tone::None) => "A\u{00CA}",
        (true, VowelBase::ABreve, Tone::Acute) => "A\u{00C9}",
        (true, VowelBase::ABreve, Tone::Grave) => "A\u{00C8}",
        (true, VowelBase::ABreve, Tone::Hook) => "A\u{00DA}",
        (true, VowelBase::ABreve, Tone::Tilde) => "A\u{00DC}",
        (true, VowelBase::ABreve, Tone::Dot) => "A\u{00CB}",
        // â
        (false, VowelBase::ACirc, Tone::None) => "a\u{00E2}",
        (false, VowelBase::ACirc, Tone::Acute) => "a\u{00E1}",
        (false, VowelBase::ACirc, Tone::Grave) => "a\u{00E0}",
        (false, VowelBase::ACirc, Tone::Hook) => "a\u{00E5}",
        (false, VowelBase::ACirc, Tone::Tilde) => "a\u{00E3}",
        (false, VowelBase::ACirc, Tone::Dot) => "a\u{00E4}",
        (true, VowelBase::ACirc, Tone::None) => "A\u{00C2}",
        (true, VowelBase::ACirc, Tone::Acute) => "A\u{00C1}",
        (true, VowelBase::ACirc, Tone::Grave) => "A\u{00C0}",
        (true, VowelBase::ACirc, Tone::Hook) => "A\u{00C5}",
        (true, VowelBase::ACirc, Tone::Tilde) => "A\u{00C3}",
        (true, VowelBase::ACirc, Tone::Dot) => "A\u{00C4}",
        // e
        (false, VowelBase::E, Tone::Acute) => "e\u{00F9}",
        (false, VowelBase::E, Tone::Grave) => "e\u{00F8}",
        (false, VowelBase::E, Tone::Hook) => "e\u{00FB}",
        (false, VowelBase::E, Tone::Tilde) => "e\u{00F5}",
        (false, VowelBase::E, Tone::Dot) => "e\u{00EF}",
        (true, VowelBase::E, Tone::Acute) => "E\u{00D9}",
        (true, VowelBase::E, Tone::Grave) => "E\u{00D8}",
        (true, VowelBase::E, Tone::Hook) => "E\u{00DB}",
        (true, VowelBase::E, Tone::Tilde) => "E\u{00D5}",
        (true, VowelBase::E, Tone::Dot) => "E\u{00CF}",
        // ê
        (false, VowelBase::ECirc, Tone::None) => "e\u{00E2}",
        (false, VowelBase::ECirc, Tone::Acute) => "e\u{00E1}",
        (false, VowelBase::ECirc, Tone::Grave) => "e\u{00E0}",
        (false, VowelBase::ECirc, Tone::Hook) => "e\u{00E5}",
        (false, VowelBase::ECirc, Tone::Tilde) => "e\u{00E3}",
        (false, VowelBase::ECirc, Tone::Dot) => "e\u{00E4}",
        (true, VowelBase::ECirc, Tone::None) => "E\u{00C2}",
        (true, VowelBase::ECirc, Tone::Acute) => "E\u{00C1}",
        (true, VowelBase::ECirc, Tone::Grave) => "E\u{00C0}",
        (true, VowelBase::ECirc, Tone::Hook) => "E\u{00C5}",
        (true, VowelBase::ECirc, Tone::Tilde) => "E\u{00C3}",
        (true, VowelBase::ECirc, Tone::Dot) => "E\u{00C4}",
        // i
        (false, VowelBase::I, Tone::Acute) => "\u{00ED}",
        (false, VowelBase::I, Tone::Grave) => "\u{00EC}",
        (false, VowelBase::I, Tone::Hook) => "\u{00E6}",
        (false, VowelBase::I, Tone::Tilde) => "\u{00F3}",
        (false, VowelBase::I, Tone::Dot) => "\u{00F2}",
        (true, VowelBase::I, Tone::Acute) => "\u{00CD}",
        (true, VowelBase::I, Tone::Grave) => "\u{00CC}",
        (true, VowelBase::I, Tone::Hook) => "\u{00C6}",
        (true, VowelBase::I, Tone::Tilde) => "\u{00D3}",
        (true, VowelBase::I, Tone::Dot) => "\u{00D2}",
        // o
        (false, VowelBase::O, Tone::Acute) => "o\u{00F9}",
        (false, VowelBase::O, Tone::Grave) => "o\u{00F8}",
        (false, VowelBase::O, Tone::Hook) => "o\u{00FB}",
        (false, VowelBase::O, Tone::Tilde) => "o\u{00F5}",
        (false, VowelBase::O, Tone::Dot) => "o\u{00EF}",
        (true, VowelBase::O, Tone::Acute) => "O\u{00D9}",
        (true, VowelBase::O, Tone::Grave) => "O\u{00D8}",
        (true, VowelBase::O, Tone::Hook) => "O\u{00DB}",
        (true, VowelBase::O, Tone::Tilde) => "O\u{00D5}",
        (true, VowelBase::O, Tone::Dot) => "O\u{00CF}",
        // ô
        (false, VowelBase::OCirc, Tone::None) => "o\u{00E2}",
        (false, VowelBase::OCirc, Tone::Acute) => "o\u{00E1}",
        (false, VowelBase::OCirc, Tone::Grave) => "o\u{00E0}",
        (false, VowelBase::OCirc, Tone::Hook) => "o\u{00E5}",
        (false, VowelBase::OCirc, Tone::Tilde) => "o\u{00E3}",
        (false, VowelBase::OCirc, Tone::Dot) => "o\u{00E4}",
        (true, VowelBase::OCirc, Tone::None) => "O\u{00C2}",
        (true, VowelBase::OCirc, Tone::Acute) => "O\u{00C1}",
        (true, VowelBase::OCirc, Tone::Grave) => "O\u{00C0}",
        (true, VowelBase::OCirc, Tone::Hook) => "O\u{00C5}",
        (true, VowelBase::OCirc, Tone::Tilde) => "O\u{00C3}",
        (true, VowelBase::OCirc, Tone::Dot) => "O\u{00C4}",
        // ơ
        (false, VowelBase::OHorn, Tone::None) => "\u{00F4}",
        (false, VowelBase::OHorn, Tone::Acute) => "\u{00F4}\u{00F9}",
        (false, VowelBase::OHorn, Tone::Grave) => "\u{00F4}\u{00F8}",
        (false, VowelBase::OHorn, Tone::Hook) => "\u{00F4}\u{00FB}",
        (false, VowelBase::OHorn, Tone::Tilde) => "\u{00F4}\u{00F5}",
        (false, VowelBase::OHorn, Tone::Dot) => "\u{00F4}\u{00EF}",
        (true, VowelBase::OHorn, Tone::None) => "\u{00D4}",
        (true, VowelBase::OHorn, Tone::Acute) => "\u{00D4}\u{00D9}",
        (true, VowelBase::OHorn, Tone::Grave) => "\u{00D4}\u{00D8}",
        (true, VowelBase::OHorn, Tone::Hook) => "\u{00D4}\u{00DB}",
        (true, VowelBase::OHorn, Tone::Tilde) => "\u{00D4}\u{00D5}",
        (true, VowelBase::OHorn, Tone::Dot) => "\u{00D4}\u{00CF}",
        // u
        (false, VowelBase::U, Tone::Acute) => "u\u{00F9}",
        (false, VowelBase::U, Tone::Grave) => "u\u{00F8}",
        (false, VowelBase::U, Tone::Hook) => "u\u{00FB}",
        (false, VowelBase::U, Tone::Tilde) => "u\u{00F5}",
        (false, VowelBase::U, Tone::Dot) => "u\u{00EF}",
        (true, VowelBase::U, Tone::Acute) => "U\u{00D9}",
        (true, VowelBase::U, Tone::Grave) => "U\u{00D8}",
        (true, VowelBase::U, Tone::Hook) => "U\u{00DB}",
        (true, VowelBase::U, Tone::Tilde) => "U\u{00D5}",
        (true, VowelBase::U, Tone::Dot) => "U\u{00CF}",
        // ư
        (false, VowelBase::UHorn, Tone::None) => "\u{00F6}",
        (false, VowelBase::UHorn, Tone::Acute) => "\u{00F6}\u{00F9}",
        (false, VowelBase::UHorn, Tone::Grave) => "\u{00F6}\u{00F8}",
        (false, VowelBase::UHorn, Tone::Hook) => "\u{00F6}\u{00FB}",
        (false, VowelBase::UHorn, Tone::Tilde) => "\u{00F6}\u{00F5}",
        (false, VowelBase::UHorn, Tone::Dot) => "\u{00F6}\u{00EF}",
        (true, VowelBase::UHorn, Tone::None) => "\u{00D6}",
        (true, VowelBase::UHorn, Tone::Acute) => "\u{00D6}\u{00D9}",
        (true, VowelBase::UHorn, Tone::Grave) => "\u{00D6}\u{00D8}",
        (true, VowelBase::UHorn, Tone::Hook) => "\u{00D6}\u{00DB}",
        (true, VowelBase::UHorn, Tone::Tilde) => "\u{00D6}\u{00D5}",
        (true, VowelBase::UHorn, Tone::Dot) => "\u{00D6}\u{00CF}",
        // y
        (false, VowelBase::Y, Tone::Acute) => "y\u{00F9}",
        (false, VowelBase::Y, Tone::Grave) => "y\u{00F8}",
        (false, VowelBase::Y, Tone::Hook) => "y\u{00FB}",
        (false, VowelBase::Y, Tone::Tilde) => "y\u{00F5}",
        (false, VowelBase::Y, Tone::Dot) => "\u{00EE}",
        (true, VowelBase::Y, Tone::Acute) => "Y\u{00D9}",
        (true, VowelBase::Y, Tone::Grave) => "Y\u{00D8}",
        (true, VowelBase::Y, Tone::Hook) => "Y\u{00DB}",
        (true, VowelBase::Y, Tone::Tilde) => "Y\u{00D5}",
        (true, VowelBase::Y, Tone::Dot) => "\u{00CE}",
        _ => return None,
    };
    Some(s)
}

/// Convert Unicode (NFC or NFD) Vietnamese text into full VNI Windows encoding.
#[must_use]
pub fn unicode_to_vni_windows(input: &str) -> String {
    let nfc = normalize_vietnamese_nfd_to_nfc(input);
    let mut out = String::with_capacity(nfc.len() + 16);
    for ch in nfc.chars() {
        if let Some(vni) = vni_windows_for_char(ch) {
            out.push_str(vni);
        } else {
            out.push(ch);
        }
    }
    out
}
