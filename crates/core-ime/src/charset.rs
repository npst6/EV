// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Zero-dependency Vietnamese legacy charset converter (Unicode <-> TCVN3 / VNI Windows)
//! for legacy documents, CAD, Photoshop, and Corel workflows.

/// Mapping pairs `(unicode_char, tcvn3_codepoint)` for lowercase Vietnamese vowels & `đ`.
const TCVN3_TABLE: [(char, char); 67] = [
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
    ('Đ', '\u{00A7}'),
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

/// Convert Unicode UTF-8 Vietnamese text into TCVN3 (ABC) codepoints.
#[must_use]
pub fn unicode_to_tcvn3(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if let Some((_, tcvn)) = TCVN3_TABLE.iter().find(|&&(u, _)| u == ch) {
            out.push(*tcvn);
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

/// Convert Unicode Vietnamese text into VNI Windows 2-byte combining sequences (common legacy subset).
#[must_use]
pub fn unicode_to_vni_windows(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            'đ' => out.push('\u{00F1}'),
            'Đ' => out.push('\u{00D1}'),
            'ă' => out.push_str("a\u{00EA}"),
            'â' => out.push_str("a\u{00E2}"),
            'ê' => out.push_str("e\u{00E2}"),
            'ô' => out.push_str("o\u{00E2}"),
            'ơ' => out.push('\u{00F4}'),
            'ư' => out.push('\u{00F6}'),
            other => out.push(other),
        }
    }
    out
}
