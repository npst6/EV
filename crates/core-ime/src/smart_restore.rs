// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Smart Restore heuristics: detect English words, code identifiers, URLs,
//! and impossible Vietnamese consonant clusters so the engine restores raw ASCII cleanly.

use crate::tables::is_vietnamese_vowel;

/// Invalid ASCII letters that never appear in standard Vietnamese syllables.
const NON_VIETNAMESE_LETTERS: [char; 4] = ['f', 'j', 'w', 'z'];

/// Common English / code onset clusters that cannot start a Vietnamese syllable.
const NON_VN_ONSETS: [&str; 16] = [
    "bl", "br", "cl", "cr", "dr", "fl", "fr", "gl", "gr", "pl", "pr", "sc", "sh", "sk", "sl", "st",
];

/// Returns `true` if the raw ASCII buffer looks like a non-Vietnamese token
/// (URL, code identifier, or invalid consonant cluster) that should be restored to raw ASCII.
#[must_use]
pub fn should_smart_restore(raw_ascii: &str, rendered: &str) -> bool {
    if raw_ascii.len() < 2 {
        return false;
    }

    // 1. URL / email / file path / code symbols
    if raw_ascii.contains("://")
        || raw_ascii.contains('@')
        || raw_ascii.contains('_')
        || raw_ascii.contains('.')
        || raw_ascii.contains('/')
        || raw_ascii.contains('\\')
    {
        return true;
    }

    // 2. camelCase or unconsumed digits mixed into identifier (e.g., `useState`, `v2test`, `http2`).
    // Check `rendered` for digits so valid VNI tone/diacritic digits (`vie6t5` -> `việt`) are not false-restored.
    let mut saw_lower = false;
    for ch in raw_ascii.chars() {
        if ch.is_ascii_lowercase() {
            saw_lower = true;
        } else if ch.is_ascii_uppercase() && saw_lower {
            return true;
        }
    }
    if rendered.chars().any(|c| c.is_ascii_digit()) && rendered.chars().any(char::is_alphabetic) {
        return true;
    }

    let lower_rendered = rendered.to_lowercase();
    // 3. Rendered syllable still contains `f`, `j`, `w`, `z`
    if lower_rendered
        .chars()
        .any(|c| NON_VIETNAMESE_LETTERS.contains(&c))
    {
        return true;
    }

    // 4. Impossible onset cluster at start of rendered word
    if NON_VN_ONSETS
        .iter()
        .any(|prefix| lower_rendered.starts_with(prefix))
    {
        return true;
    }

    // 5. Three or more consecutive consonants in rendered word (excluding valid `ngh`)
    let mut cons_run = 0usize;
    let mut run_buf = String::new();
    for ch in lower_rendered.chars() {
        if ch.is_alphabetic() && !is_vietnamese_vowel(ch) {
            cons_run += 1;
            run_buf.push(ch);
            if cons_run >= 3 && run_buf != "ngh" {
                return true;
            }
        } else {
            cons_run = 0;
            run_buf.clear();
        }
    }

    // 6. Monosyllabic Vietnamese phonotactics: a single Vietnamese word NEVER has two separate
    //    vowel nuclei divided by consonant(s) (`V + C+ + V`, e.g., `antigravity`, `apple`, `focus`, `window`).
    let mut vowel_groups = 0usize;
    let mut in_vowel_group = false;
    for ch in lower_rendered.chars() {
        if is_vietnamese_vowel(ch) {
            if !in_vowel_group {
                vowel_groups += 1;
                in_vowel_group = true;
            }
        } else if ch.is_alphabetic() {
            in_vowel_group = false;
        }
    }
    vowel_groups >= 2
}
