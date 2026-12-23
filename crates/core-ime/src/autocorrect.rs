// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Zero-dependency, deterministic Vietnamese fast-typing auto-correction.
//!
//! Only operates on words that already carry Vietnamese diacritics (`!word.is_ascii()`)
//! so English words, code identifiers, and URLs are never altered.

use crate::tables::decompose_vowel;

/// Auto-correct unambiguous Vietnamese fast-typing mistakes on word boundary:
/// 1. Consecutive duplicate identical letters (`tấtt` -> `tất`, `kkhông` -> `không`, `nàyy` -> `này`, `luôôn` -> `luôn`).
/// 2. Diacritic vowel followed by its own plain base (`luôon` -> `luôn`, `khôong` -> `không`, `tiếeng` -> `tiếng`).
/// 3. Transposed 2-consonant Vietnamese codas (`hn` -> `nh`, `gn` -> `ng`, `hc` -> `ch`):
///    `địhn` -> `định`, `khôgn` -> `không`, `cáhc` -> `cách`.
///
/// Returns `Some(corrected)` if a fix was applied, or `None` if already clean.
#[must_use]
pub fn autocorrect_vietnamese_word(word: &str) -> Option<String> {
    if word.len() < 2 || word.is_ascii() {
        return None;
    }
    if !word.chars().all(char::is_alphabetic) {
        return None;
    }

    let mut chars: Vec<char> = Vec::with_capacity(word.chars().count());

    // Pass 1 & 2: collapse consecutive identical chars & diacritic vowel + plain same-base vowel.
    for ch in word.chars() {
        if let Some(&prev) = chars.last() {
            if prev.to_lowercase().eq(ch.to_lowercase()) {
                continue;
            }
            if let (Some((pb, _, _)), Some((cb, ct, _))) =
                (decompose_vowel(prev), decompose_vowel(ch))
            {
                if pb.has_diacritic()
                    && !cb.has_diacritic()
                    && ct == crate::tables::Tone::None
                    && pb.to_ascii_lower() == cb.to_ascii_lower()
                {
                    continue;
                }
            }
        }
        chars.push(ch);
    }

    // Pass 3: fix transposed 2-consonant Vietnamese codas (`hn` -> `nh`, `gn` -> `ng`, `hc` -> `ch`).
    let len = chars.len();
    if len >= 3 {
        let a = chars[len - 2];
        let b = chars[len - 1];
        let al = a.to_ascii_lowercase();
        let bl = b.to_ascii_lowercase();
        let swapped = match (al, bl) {
            ('h', 'n') => Some((
                if a.is_ascii_uppercase() { 'N' } else { 'n' },
                if b.is_ascii_uppercase() { 'H' } else { 'h' },
            )),
            ('g', 'n') => Some((
                if a.is_ascii_uppercase() { 'N' } else { 'n' },
                if b.is_ascii_uppercase() { 'G' } else { 'g' },
            )),
            ('h', 'c') => Some((
                if a.is_ascii_uppercase() { 'C' } else { 'c' },
                if b.is_ascii_uppercase() { 'H' } else { 'h' },
            )),
            _ => None,
        };
        if let Some((na, nb)) = swapped {
            chars[len - 2] = na;
            chars[len - 1] = nb;
        }
    }

    let corrected: String = chars.into_iter().collect();
    if corrected != word {
        Some(corrected)
    } else {
        None
    }
}
