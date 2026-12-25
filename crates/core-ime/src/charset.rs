// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Bộ chuyển đổi bảng mã tiếng Việt cổ điển (Unicode NFC/NFD ↔ TCVN3 / VNI Windows) không phụ thuộc ngoài,
//! phục vụ tài liệu cũ, CAD, Photoshop và Corel.

use crate::tables::{compose_vowel, decompose_vowel, Tone, VowelBase};

/// Chuẩn hóa chuỗi Unicode NFD tiếng Việt (macOS/PDF, vd `a` + `\u{0301}` → `á`)
/// sang NFC dựng sẵn để chuyển mã Clipboard không bị rớt dấu rời.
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
            '\u{0302}' => Some((Some('c'), None)), // dấu mũ ^
            '\u{0306}' => Some((Some('b'), None)), // dấu trăng ˘
            '\u{031B}' => Some((Some('h'), None)), // dấu móc ̛
            _ => None,
        };
        if let (Some(prev), Some((shape, tone_opt))) = (pending, combining) {
            if let Some((base, cur_tone, upper)) = decompose_vowel(prev) {
                let shaped = match (base, shape) {
                    (VowelBase::A, Some('c')) => Some(VowelBase::ACirc),
                    (VowelBase::A, Some('b')) => Some(VowelBase::ABreve),
                    (VowelBase::E, Some('c')) => Some(VowelBase::ECirc),
                    (VowelBase::O, Some('c')) => Some(VowelBase::OCirc),
                    (VowelBase::O, Some('h')) => Some(VowelBase::OHorn),
                    (VowelBase::U, Some('h')) => Some(VowelBase::UHorn),
                    (_, None) => Some(base),
                    // Dấu tổ hợp không tồn tại trong tiếng Việt (vd `i` + `^` = `î`, `u` + `^` = `û`):
                    // giữ nguyên ký tự gốc và dấu tổ hợp thay vì xóa mất dấu.
                    (_, Some(_)) => None,
                };
                if let Some(next_base) = shaped {
                    let next_tone = tone_opt.unwrap_or(cur_tone);
                    pending = Some(compose_vowel(next_base, next_tone, upper));
                    continue;
                }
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

/// Bảng ánh xạ `(unicode_char, tcvn3_codepoint)` cho nguyên âm tiếng Việt & `đ`/`Đ`.
/// TCVN3 (ABC) dùng mã chữ hoa riêng (`Ă=0xA1..Đ=0xA7`) và quy nguyên âm hoa có dấu sang mã tương ứng.
const TCVN3_TABLE: [(char, char); 74] = [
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
    ('ỵ', '\u{00FE}'),
];

/// Chuyển văn bản Unicode (NFC hoặc NFD) tiếng Việt sang mã TCVN3 (ABC), gồm cả tiêu đề in hoa.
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

/// Chuyển mã TCVN3 (ABC) ngược lại sang Unicode UTF-8 tiếng Việt chuẩn.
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

/// Bảng mã VNI Windows đầy đủ cho 12 nguyên âm × 6 thanh điệu × hoa/thường + `đ`/`Đ`.
fn vni_windows_for_char(ch: char) -> Option<&'static str> {
    if ch == 'đ' {
        return Some("\u{00F1}");
    }
    if ch == 'Đ' {
        return Some("\u{00D1}");
    }
    let (base, tone, upper) = decompose_vowel(ch)?;
    let s = match (upper, base, tone) {
        // Nguyên âm thường mang thanh điệu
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

/// Chuyển văn bản Unicode (NFC hoặc NFD) tiếng Việt sang bảng mã VNI Windows đầy đủ.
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

/// Giải mã chuỗi 2 ký tự VNI Windows (chữ gốc + mã dấu/thanh) thành một ký tự Unicode.
fn vni_windows_pair_to_unicode(c0: char, c1: char) -> Option<char> {
    let ch = match (c0, c1) {
        // a
        ('a', '\u{00F9}') => 'á',
        ('a', '\u{00F8}') => 'à',
        ('a', '\u{00FB}') => 'ả',
        ('a', '\u{00F5}') => 'ã',
        ('a', '\u{00EF}') => 'ạ',
        ('A', '\u{00D9}') => 'Á',
        ('A', '\u{00D8}') => 'À',
        ('A', '\u{00DB}') => 'Ả',
        ('A', '\u{00D5}') => 'Ã',
        ('A', '\u{00CF}') => 'Ạ',
        // â
        ('a', '\u{00E2}') => 'â',
        ('a', '\u{00E1}') => 'ấ',
        ('a', '\u{00E0}') => 'ầ',
        ('a', '\u{00E5}') => 'ẩ',
        ('a', '\u{00E3}') => 'ẫ',
        ('a', '\u{00E4}') => 'ậ',
        ('A', '\u{00C2}') => 'Â',
        ('A', '\u{00C1}') => 'Ấ',
        ('A', '\u{00C0}') => 'Ầ',
        ('A', '\u{00C5}') => 'Ẩ',
        ('A', '\u{00C3}') => 'Ẫ',
        ('A', '\u{00C4}') => 'Ậ',
        // ă
        ('a', '\u{00EA}') => 'ă',
        ('a', '\u{00E9}') => 'ắ',
        ('a', '\u{00E8}') => 'ằ',
        ('a', '\u{00FA}') => 'ẳ',
        ('a', '\u{00FC}') => 'ẵ',
        ('a', '\u{00EB}') => 'ặ',
        ('A', '\u{00CA}') => 'Ă',
        ('A', '\u{00C9}') => 'Ắ',
        ('A', '\u{00C8}') => 'Ằ',
        ('A', '\u{00DA}') => 'Ẳ',
        ('A', '\u{00DC}') => 'Ẵ',
        ('A', '\u{00CB}') => 'Ặ',
        // e
        ('e', '\u{00F9}') => 'é',
        ('e', '\u{00F8}') => 'è',
        ('e', '\u{00FB}') => 'ẻ',
        ('e', '\u{00F5}') => 'ẽ',
        ('e', '\u{00EF}') => 'ẹ',
        ('E', '\u{00D9}') => 'É',
        ('E', '\u{00D8}') => 'È',
        ('E', '\u{00DB}') => 'Ẻ',
        ('E', '\u{00D5}') => 'Ẽ',
        ('E', '\u{00CF}') => 'Ẹ',
        // ê
        ('e', '\u{00E2}') => 'ê',
        ('e', '\u{00E1}') => 'ế',
        ('e', '\u{00E0}') => 'ề',
        ('e', '\u{00E5}') => 'ể',
        ('e', '\u{00E3}') => 'ễ',
        ('e', '\u{00E4}') => 'ệ',
        ('E', '\u{00C2}') => 'Ê',
        ('E', '\u{00C1}') => 'Ế',
        ('E', '\u{00C0}') => 'Ề',
        ('E', '\u{00C5}') => 'Ể',
        ('E', '\u{00C3}') => 'Ễ',
        ('E', '\u{00C4}') => 'Ệ',
        // o
        ('o', '\u{00F9}') => 'ó',
        ('o', '\u{00F8}') => 'ò',
        ('o', '\u{00FB}') => 'ỏ',
        ('o', '\u{00F5}') => 'õ',
        ('o', '\u{00EF}') => 'ọ',
        ('O', '\u{00D9}') => 'Ó',
        ('O', '\u{00D8}') => 'Ò',
        ('O', '\u{00DB}') => 'Ỏ',
        ('O', '\u{00D5}') => 'Õ',
        ('O', '\u{00CF}') => 'Ọ',
        // ô
        ('o', '\u{00E2}') => 'ô',
        ('o', '\u{00E1}') => 'ố',
        ('o', '\u{00E0}') => 'ồ',
        ('o', '\u{00E5}') => 'ổ',
        ('o', '\u{00E3}') => 'ỗ',
        ('o', '\u{00E4}') => 'ộ',
        ('O', '\u{00C2}') => 'Ô',
        ('O', '\u{00C1}') => 'Ố',
        ('O', '\u{00C0}') => 'Ồ',
        ('O', '\u{00C5}') => 'Ổ',
        ('O', '\u{00C3}') => 'Ỗ',
        ('O', '\u{00C4}') => 'Ộ',
        // ơ
        ('\u{00F4}', '\u{00F9}') => 'ớ',
        ('\u{00F4}', '\u{00F8}') => 'ờ',
        ('\u{00F4}', '\u{00FB}') => 'ở',
        ('\u{00F4}', '\u{00F5}') => 'ỡ',
        ('\u{00F4}', '\u{00EF}') => 'ợ',
        ('\u{00D4}', '\u{00D9}') => 'Ớ',
        ('\u{00D4}', '\u{00D8}') => 'Ờ',
        ('\u{00D4}', '\u{00DB}') => 'Ở',
        ('\u{00D4}', '\u{00D5}') => 'Ỡ',
        ('\u{00D4}', '\u{00CF}') => 'Ợ',
        // u
        ('u', '\u{00F9}') => 'ú',
        ('u', '\u{00F8}') => 'ù',
        ('u', '\u{00FB}') => 'ủ',
        ('u', '\u{00F5}') => 'ũ',
        ('u', '\u{00EF}') => 'ụ',
        ('U', '\u{00D9}') => 'Ú',
        ('U', '\u{00D8}') => 'Ù',
        ('U', '\u{00DB}') => 'Ủ',
        ('U', '\u{00D5}') => 'Ũ',
        ('U', '\u{00CF}') => 'Ụ',
        // ư
        ('\u{00F6}', '\u{00F9}') => 'ứ',
        ('\u{00F6}', '\u{00F8}') => 'ừ',
        ('\u{00F6}', '\u{00FB}') => 'ử',
        ('\u{00F6}', '\u{00F5}') => 'ữ',
        ('\u{00F6}', '\u{00EF}') => 'ự',
        ('\u{00D6}', '\u{00D9}') => 'Ứ',
        ('\u{00D6}', '\u{00D8}') => 'Ừ',
        ('\u{00D6}', '\u{00DB}') => 'Ử',
        ('\u{00D6}', '\u{00D5}') => 'Ữ',
        ('\u{00D6}', '\u{00CF}') => 'Ự',
        // y
        ('y', '\u{00F9}') => 'ý',
        ('y', '\u{00F8}') => 'ỳ',
        ('y', '\u{00FB}') => 'ỷ',
        ('y', '\u{00F5}') => 'ỹ',
        ('Y', '\u{00D9}') => 'Ý',
        ('Y', '\u{00D8}') => 'Ỳ',
        ('Y', '\u{00DB}') => 'Ỷ',
        ('Y', '\u{00D5}') => 'Ỹ',
        _ => return None,
    };
    Some(ch)
}

/// Chuyển văn bản bảng mã VNI Windows ngược lại sang Unicode NFC.
#[must_use]
pub fn vni_windows_to_unicode(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() {
            if let Some(u) = vni_windows_pair_to_unicode(chars[i], chars[i + 1]) {
                out.push(u);
                i += 2;
                continue;
            }
        }
        let single = match chars[i] {
            '\u{00F1}' => 'đ',
            '\u{00D1}' => 'Đ',
            '\u{00F4}' => 'ơ',
            '\u{00D4}' => 'Ơ',
            '\u{00F6}' => 'ư',
            '\u{00D6}' => 'Ư',
            '\u{00ED}' => 'í',
            '\u{00EC}' => 'ì',
            '\u{00E6}' => 'ỉ',
            '\u{00F3}' => 'ĩ',
            '\u{00F2}' => 'ị',
            '\u{00CD}' => 'Í',
            '\u{00CC}' => 'Ì',
            '\u{00C6}' => 'Ỉ',
            '\u{00D3}' => 'Ĩ',
            '\u{00D2}' => 'Ị',
            '\u{00EE}' => 'ỵ',
            '\u{00CE}' => 'Ỵ',
            other => other,
        };
        out.push(single);
        i += 1;
    }
    out
}

/// Xóa toàn bộ dấu thanh, dấu mũ/móc và nét ngang `đ/Đ` trong khi vẫn giữ kiểu chữ hoa/thường.
#[must_use]
pub fn strip_vietnamese_diacritics(input: &str) -> String {
    let nfc = normalize_vietnamese_nfd_to_nfc(input);
    let mut out = String::with_capacity(nfc.len());
    for ch in nfc.chars() {
        if ch == 'đ' {
            out.push('d');
        } else if ch == 'Đ' {
            out.push('D');
        } else if let Some((base, _, upper)) = decompose_vowel(ch) {
            let ascii = match base {
                VowelBase::A | VowelBase::ACirc | VowelBase::ABreve => 'a',
                VowelBase::E | VowelBase::ECirc => 'e',
                VowelBase::I => 'i',
                VowelBase::O | VowelBase::OCirc | VowelBase::OHorn => 'o',
                VowelBase::U | VowelBase::UHorn => 'u',
                VowelBase::Y => 'y',
            };
            out.push(if upper {
                ascii.to_ascii_uppercase()
            } else {
                ascii
            });
        } else {
            out.push(ch);
        }
    }
    out
}

/// Đổi văn bản tiếng Việt sang CHỮ HOA toàn bộ (`Tiếng Việt` → `TIẾNG VIỆT`).
#[must_use]
pub fn to_uppercase_vietnamese(input: &str) -> String {
    normalize_vietnamese_nfd_to_nfc(input).to_uppercase()
}

/// Đổi văn bản tiếng Việt sang chữ thường toàn bộ (`TIẾNG VIỆT` → `tiếng việt`).
#[must_use]
pub fn to_lowercase_vietnamese(input: &str) -> String {
    normalize_vietnamese_nfd_to_nfc(input).to_lowercase()
}

/// Viết Hoa Chữ Cái Đầu Mỗi Từ (`tiếng việt nam` → `Tiếng Việt Nam`).
#[must_use]
pub fn to_title_case_vietnamese(input: &str) -> String {
    let nfc = normalize_vietnamese_nfd_to_nfc(input);
    let mut out = String::with_capacity(nfc.len());
    let mut start_of_word = true;
    for ch in nfc.chars() {
        if ch.is_alphabetic() {
            if start_of_word {
                for up in ch.to_uppercase() {
                    out.push(up);
                }
                start_of_word = false;
            } else {
                for lo in ch.to_lowercase() {
                    out.push(lo);
                }
            }
        } else {
            out.push(ch);
            start_of_word = !ch.is_numeric();
        }
    }
    out
}

/// Đảo chữ hoa ↔ chữ thường (`Tiếng Việt` → `tIẾNG vIỆT`).
#[must_use]
pub fn invert_case_vietnamese(input: &str) -> String {
    let nfc = normalize_vietnamese_nfd_to_nfc(input);
    let mut out = String::with_capacity(nfc.len());
    for ch in nfc.chars() {
        if ch.is_uppercase() {
            for lo in ch.to_lowercase() {
                out.push(lo);
            }
        } else if ch.is_lowercase() {
            for up in ch.to_uppercase() {
                out.push(up);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Tự nhận diện bảng mã cũ (VNI Windows / TCVN3) hoặc NFD tổ hợp rồi đổi về Unicode NFC.
/// Giữ nguyên nếu chuỗi đã là Unicode NFC chuẩn (kể cả tiếng Việt chỉ có dấu Latin-1 như `bà có cá, cô bé`).
#[must_use]
pub fn auto_to_unicode(input: &str) -> String {
    let nfc = normalize_vietnamese_nfd_to_nfc(input);
    // Văn bản Unicode tiếng Việt thật dùng điểm mã mở rộng (`đ/Đ/ă/ơ/ư` hoặc U+1EA0..U+1EF9)
    // không bao giờ xuất hiện trong luồng byte TCVN3 hoặc VNI Windows.
    if nfc.chars().any(is_strict_vietnamese_unicode) {
        return nfc;
    }
    let from_vni = if looks_like_vni_windows(&nfc) {
        vni_windows_to_unicode(&nfc)
    } else {
        nfc.clone()
    };
    let from_tcvn3 = if looks_like_tcvn3(&nfc) {
        tcvn3_to_unicode(&nfc)
    } else {
        nfc.clone()
    };
    let vni_score = if from_vni != nfc {
        score_vietnamese_unicode(&from_vni)
    } else {
        0
    };
    let tcvn3_score = if from_tcvn3 != nfc {
        score_vietnamese_unicode(&from_tcvn3)
    } else {
        0
    };
    if vni_score > tcvn3_score && vni_score > 0 {
        from_vni
    } else if tcvn3_score > 0 {
        from_tcvn3
    } else {
        nfc
    }
}

/// Kiểm tra chuỗi có dấu hiệu VNI Windows (nguyên âm ASCII ghép dấu hoặc `ö`/`ñ`).
fn looks_like_vni_windows(s: &str) -> bool {
    let mut prev_ascii_vowel = false;
    for ch in s.chars() {
        if matches!(ch, 'ö' | 'Ö' | 'ñ' | 'Ñ')
            || (prev_ascii_vowel && ('\u{00C0}'..='\u{00FF}').contains(&ch))
        {
            return true;
        }
        prev_ascii_vowel = matches!(ch.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
    }
    false
}

/// Kiểm tra nhanh chuỗi có byte thuộc vùng mã riêng của TCVN3 (`0xA1..=0xAE`, `0xB5..=0xBE`).
fn looks_like_tcvn3(s: &str) -> bool {
    s.chars().any(|ch| {
        ('\u{00A1}'..='\u{00AE}').contains(&ch) || ('\u{00B5}'..='\u{00BE}').contains(&ch)
    })
}

#[inline]
fn is_strict_vietnamese_unicode(ch: char) -> bool {
    ('\u{1EA0}'..='\u{1EF9}').contains(&ch)
        || matches!(ch, 'đ' | 'Đ' | 'ă' | 'Ă' | 'ơ' | 'Ơ' | 'ư' | 'Ư')
}

#[inline]
fn score_vietnamese_unicode(s: &str) -> usize {
    let mut score = 0usize;
    for ch in s.chars() {
        if is_strict_vietnamese_unicode(ch) {
            score += 4;
        } else if decompose_vowel(ch).is_some_and(|(b, t, _)| {
            t != Tone::None
                || !matches!(
                    b,
                    VowelBase::A
                        | VowelBase::E
                        | VowelBase::I
                        | VowelBase::O
                        | VowelBase::U
                        | VowelBase::Y
                )
        }) {
            score += 1;
        }
    }
    score
}

/// Giới hạn kích thước văn bản chuyển mã clipboard (2 MB) để tránh bùng RAM / treo máy.
const MAX_TRANSFORM_BYTES: usize = 2 * 1024 * 1024;

/// Bộ điều phối chuyển mã Clipboard dùng chung cho Windows, macOS và Linux:
/// - `0`: Unicode → TCVN3 (ABC)
/// - `1`: TCVN3 (ABC) → Unicode
/// - `2`: Unicode → VNI Windows
/// - `3`: VNI Windows → Unicode
/// - `4`: Bỏ dấu tiếng Việt
/// - `5`: CHỮ HOA toàn bộ
/// - `6`: chữ thường toàn bộ
/// - `7`: Title Case (Viết Hoa Đầu Từ)
/// - `8`: Invert case (Đảo HOA ↔ thường)
/// - `9`: Auto-detect (TCVN3 / VNI Windows / NFD) -> Unicode NFC
#[must_use]
pub fn transform_vietnamese_text(input: &str, mode: u8) -> String {
    if input.len() > MAX_TRANSFORM_BYTES {
        return input.to_owned();
    }
    match mode {
        0 => unicode_to_tcvn3(input),
        1 => tcvn3_to_unicode(input),
        2 => unicode_to_vni_windows(input),
        3 => vni_windows_to_unicode(input),
        4 => strip_vietnamese_diacritics(input),
        5 => to_uppercase_vietnamese(input),
        6 => to_lowercase_vietnamese(input),
        7 => to_title_case_vietnamese(input),
        8 => invert_case_vietnamese(input),
        9 => auto_to_unicode(input),
        _ => input.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_to_unicode_detects_tcvn3_vni_nfd_and_preserves_unicode() {
        let sample = "Tiếng Việt đẹp lắm";
        assert_eq!(auto_to_unicode(sample), sample);
        let tcvn3 = unicode_to_tcvn3(sample);
        assert_eq!(auto_to_unicode(&tcvn3), sample);
        let vni = unicode_to_vni_windows(sample);
        assert_eq!(auto_to_unicode(&vni), sample);
        assert_eq!(auto_to_unicode("hello world 123"), "hello world 123");
        assert_eq!(transform_vietnamese_text(&vni, 9), sample);
    }

    #[test]
    fn vni_windows_round_trips_full_vietnamese_pangram() {
        let sample = "Tiếng Việt ĐẸP lắm! Ăn ở, ươm mầm, khuya khoắt, ĐÀ NẴNG — 123";
        let vni = unicode_to_vni_windows(sample);
        assert_ne!(vni, sample);
        assert_eq!(vni_windows_to_unicode(&vni), sample);
    }

    #[test]
    fn strip_diacritics_and_case_transforms_work_on_vietnamese() {
        assert_eq!(
            strip_vietnamese_diacritics("Tiếng Việt Đà Nẵng 123"),
            "Tieng Viet Da Nang 123"
        );
        assert_eq!(
            to_uppercase_vietnamese("tiếng việt đệ nhất"),
            "TIẾNG VIỆT ĐỆ NHẤT"
        );
        assert_eq!(
            to_lowercase_vietnamese("TIẾNG VIỆT ĐỆ NHẤT"),
            "tiếng việt đệ nhất"
        );
        assert_eq!(
            to_title_case_vietnamese("tiếng VIỆT đà nẵng"),
            "Tiếng Việt Đà Nẵng"
        );
        assert_eq!(invert_case_vietnamese("Tiếng Việt"), "tIẾNG vIỆT");
        assert_eq!(transform_vietnamese_text("Đà Nẵng", 4), "Da Nang");
    }

    #[test]
    fn tcvn3_round_trips_y_dot_and_nfd_preserves_foreign_combining() {
        let word = "kỵ tỵ mỵ lỵ";
        assert_eq!(tcvn3_to_unicode(&unicode_to_tcvn3(word)), word);
        // `i` + U+0302 (`î`) không phải nguyên âm tiếng Việt nên phải giữ nguyên dấu tổ hợp.
        let foreign = "i\u{0302} u\u{0302}";
        assert_eq!(normalize_vietnamese_nfd_to_nfc(foreign), foreign);
        // Tiếng Việt chỉ dùng dấu Latin-1 (`à/á/ó/ô/é`) và tiếng Pháp không được biến thành VNI Windows.
        assert_eq!(auto_to_unicode("bà có cá, cô bé"), "bà có cá, cô bé");
        assert_eq!(auto_to_unicode("hôtel"), "hôtel");
    }
}
