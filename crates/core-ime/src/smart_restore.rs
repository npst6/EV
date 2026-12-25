// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Smart Restore heuristics: detect English words, code identifiers, URLs,
//! and impossible Vietnamese consonant clusters so the engine restores raw ASCII cleanly.

use crate::en_dict_generated::is_common_english_exception;
use crate::tables::{decompose_vowel, is_vietnamese_vowel, is_vn_alpha, vn_to_lower, VowelBase};
use crate::vn_dict_generated::is_valid_vietnamese_syllable;

/// Unambiguous English/tech words that NEVER collide with any real everyday Vietnamese syllable.
/// Valid Vietnamese syllables (`lát`, `rét`, `sót`, `lít`, `hót`, `mót`, `cót`, `bét`, `tét`,
/// `rút`, `trê`) ALWAYS take priority when typing Vietnamese (matching classic IME behavior).
const EXACT_EN_PRIORITY: &[&str] = &[
    "asap", "aws", "beep", "core", "css", "erp", "eur", "for", "git", "jsx", "jwt", "more", "port",
    "pos", "raw", "soon", "sort", "sos", "sql", "ssh", "true", "tsx", "use", "user", "usr", "ux",
    "was", "wrong",
];

/// Từ khóa lập trình trùng chữ Việt (`var` / "vả"): chỉ giữ nguyên trong trình soạn code.
const CODE_ONLY_WORDS: [&str; 1] = ["var"];

/// Đầu mã app (macOS) hoặc tên tệp chạy (Windows) của trình soạn code, viết thường.
const CODE_EDITORS: [&str; 12] = [
    "com.microsoft.vscode",
    "com.vscodium",
    "com.google.antigravity",
    "com.apple.dt.xcode",
    "com.jetbrains.",
    "com.sublimetext.",
    "dev.zed.zed",
    "code.exe",
    "devenv.exe",
    "idea64.exe",
    "sublime_text.exe",
    "antigravity",
];

/// `true` khi đang ở trình soạn code và gõ đúng một từ khóa trùng chữ Việt.
#[must_use]
pub fn is_code_word_in_editor(raw_ascii: &str, app_id: &str) -> bool {
    let app = app_id.to_ascii_lowercase();
    CODE_ONLY_WORDS
        .iter()
        .any(|w| raw_ascii.eq_ignore_ascii_case(w))
        && CODE_EDITORS.iter().any(|editor| app.starts_with(editor))
}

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

    // 1. URL / email / file path / CLI flags / code symbols
    // Check `rendered` for `.` so VIQR nặng tone (`.`, e.g. `Vie^t.` -> `Việt`) is never false-restored.
    if raw_ascii.contains("://")
        || raw_ascii.contains('@')
        || raw_ascii.contains('_')
        || rendered.contains('.')
        || raw_ascii.contains('/')
        || raw_ascii.contains('\\')
        || raw_ascii.starts_with("--")
        || raw_ascii.starts_with('$')
        || raw_ascii.starts_with('~')
    {
        return true;
    }

    // 2. camelCase or unconsumed digits mixed into identifier (e.g., `useState`, `v2test`, `http2`).
    // Never false-trigger camelCase on valid Vietnamese syllables or 2-letter diacritics (`dD`->`đ`, `dDi`->`đi`, `aA`->`â`).
    if (raw_ascii.len() >= 3 || rendered.chars().count() >= 2)
        && !is_valid_vietnamese_syllable(rendered)
    {
        let mut saw_lower = false;
        for ch in raw_ascii.chars() {
            if ch.is_ascii_lowercase() {
                saw_lower = true;
            } else if ch.is_ascii_uppercase() && saw_lower {
                return true;
            }
        }
    }
    if rendered.chars().any(|c| c.is_ascii_digit()) && rendered.chars().any(is_vn_alpha) {
        return true;
    }

    let lower_rendered = vn_to_lower(rendered);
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
        if is_vn_alpha(ch) && !is_vietnamese_vowel(ch) {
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
    let mut last_vowel_pos: Option<usize> = None;
    let lower_chars: Vec<char> = lower_rendered.chars().collect();
    for (idx, &ch) in lower_chars.iter().enumerate() {
        if is_vietnamese_vowel(ch) {
            if !in_vowel_group {
                vowel_groups += 1;
                in_vowel_group = true;
            }
            last_vowel_pos = Some(idx);
        } else if is_vn_alpha(ch) {
            in_vowel_group = false;
        }
    }
    if vowel_groups >= 2 {
        return true;
    }

    // 7. Impossible Vietnamese coda after the vowel nucleus:
    //    In Vietnamese, the ONLY valid codas are `c`, `ch`, `m`, `n`, `ng`, `nh`, `p`, `t`.
    //    So any 1st coda consonant outside `{c, m, n, p, t}` (e.g., `push` -> `púh`, `log`, `web`, `dev`, `all`, `add`)
    //    or any 2+ consonant coda outside `{ch, ng, nh}` (`build`, `world`, `link`, `sync`, `check`, `stack`)
    //    can never end a Vietnamese syllable.
    if let Some(v_end) = last_vowel_pos {
        let coda: String = lower_chars[v_end + 1..]
            .iter()
            .copied()
            .filter(|&c| is_vn_alpha(c))
            .collect();
        let has_vn_diacritic = !rendered.is_ascii();
        let lower_raw_tail = raw_ascii.to_ascii_lowercase();
        let is_en_sh_th =
            coda == "h" && (lower_raw_tail.ends_with("sh") || lower_raw_tail.ends_with("th"));
        // Allow unambiguous Vietnamese fast-typing transposed/doubled codas (`địhn`, `khôgn`, `cáhc`, `tấtt`, `đượcc`)
        // to pass through to `autocorrect_vietnamese_word` on Space instead of reverting to raw ASCII.
        let is_recoverable_vn_typo = has_vn_diacritic
            && !is_en_sh_th
            && matches!(
                coda.as_str(),
                "h" | "g"
                    | "hn"
                    | "gn"
                    | "hc"
                    | "tt"
                    | "cc"
                    | "nn"
                    | "mm"
                    | "pp"
                    | "nhh"
                    | "ngg"
                    | "chh"
            );
        // "ăk" là địa danh Tây Nguyên (Đắk Lắk, Pắk). Từ Anh kiểu "hawk" vẫn được trả lại ở dấu cách.
        let is_highland_ak =
            coda == "k" && matches!(lower_chars[v_end], 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ');
        if !is_recoverable_vn_typo && !is_highland_ak {
            if let Some(first_coda) = coda.chars().next() {
                if !matches!(first_coda, 'c' | 'm' | 'n' | 'p' | 't') {
                    return true;
                }
                if coda.len() >= 2 && !matches!(coda.as_str(), "ch" | "ng" | "nh") {
                    return true;
                }
            }
        }
    }

    // 8. Impossible Vietnamese vowel bigrams (never occur in any Vietnamese syllable, even mid-typing):
    //    `ae` (`case`, `base`, `care`), `ea` (`read`, `team`, `near`), `ee` (`here`, `there`),
    //    `ou` (`house`, `mouse`, `out`, `our`, `group`), `ey` (`key`, `they`), `oy` (`boy`, `deploy`),
    //    `ii`, `yy`, `iy`, `yi`.
    //    Note: plain `uu` is intentionally allowed mid-word so free-order Telex/VNI `uuw` / `luuw` /
    //    `cuuws` / `cuusw` / `uu7` can form `ưu` / `lưu` / `cứu`; English `uu` words (`vacuum`, `continuum`)
    //    carry no Vietnamese diacritics and are still restored cleanly on word boundary.
    for (i, win) in lower_chars.windows(2).enumerate() {
        if let (Some((b0, _, _)), Some((b1, _, _))) =
            (decompose_vowel(win[0]), decompose_vowel(win[1]))
        {
            let a0 = b0.to_ascii_lower();
            let a1 = b1.to_ascii_lower();
            let preceded_by_u = i > 0
                && decompose_vowel(lower_chars[i - 1])
                    .is_some_and(|(pb, _, _)| matches!(pb, VowelBase::U | VowelBase::UHorn));
            let impossible_pair =
                matches!(
                    (a0, a1),
                    ('a', 'e')
                        | ('e', 'a')
                        | ('e', 'e')
                        | ('e', 'y')
                        | ('o', 'y')
                        | ('i', 'i')
                        | ('y', 'y')
                        | ('i', 'y')
                        | ('y', 'i')
                ) || (a0 == 'o' && b0 != VowelBase::OHorn && !preceded_by_u && a1 == 'u');
            if impossible_pair {
                return true;
            }
        }
    }

    false
}

/// Exact boundary-only lookup against the offline English/tech Bloom filter (`O(1)`).
/// Valid Vietnamese syllables are mathematically shielded from Bloom false positives,
/// except for the tiny curated `EXACT_EN_PRIORITY` tech-word list.
#[must_use]
pub fn is_english_exception_word(raw_ascii: &str, rendered: &str) -> bool {
    if raw_ascii.len() < 2 || !raw_ascii.is_ascii() {
        return false;
    }
    let lower = raw_ascii.to_ascii_lowercase();
    if EXACT_EN_PRIORITY.binary_search(&lower.as_str()).is_ok() {
        return true;
    }
    // "Ó" viết hoa một mình hầu như không gặp, còn "OS" thì gặp suốt; "os" thường vẫn là "ó".
    if raw_ascii == "OS" {
        return true;
    }
    if is_valid_vietnamese_syllable(rendered) {
        return false;
    }
    is_common_english_exception(raw_ascii)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_vietnamese_syllables_are_shielded_from_english_bloom_hits() {
        assert!(!is_english_exception_word("car", "cả"));
        assert!(!is_english_exception_word("bar", "bả"));
        assert!(!is_english_exception_word("has", "há"));
        assert!(!is_english_exception_word("view", "việt"));
        assert!(is_english_exception_word("view", "viê"));
        // Vietnamese-first: free-order Telex words must NEVER be hijacked to English
        assert!(!is_english_exception_word("last", "lát"));
        assert!(!is_english_exception_word("rest", "rét"));
        assert!(!is_english_exception_word("sost", "sót"));
        assert!(!is_english_exception_word("list", "lít"));
        assert!(!is_english_exception_word("host", "hót"));
        assert!(!is_english_exception_word("most", "mót"));
        assert!(!is_english_exception_word("cost", "cót"));
        assert!(!is_english_exception_word("best", "bét"));
        assert!(!is_english_exception_word("test", "tét"));
        assert!(is_english_exception_word("git", "git"));
        assert!(is_english_exception_word("ssh", "ssh"));
    }
}
