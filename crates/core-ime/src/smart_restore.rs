// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Bộ suy luận Smart Restore: nhận diện từ tiếng Anh, mã nguồn, URL và cụm phụ âm
//! không thể có trong tiếng Việt để khôi phục chuỗi ASCII gốc gọn gàng.

use crate::en_dict_generated::is_common_english_exception;
use crate::tables::{decompose_vowel, is_vietnamese_vowel, is_vn_alpha, vn_to_lower, VowelBase};
use crate::vn_dict_generated::is_valid_vietnamese_syllable;

/// Danh sách từ tiếng Anh/kỹ thuật rõ ràng không bao giờ trùng âm tiết tiếng Việt thông dụng.
/// Các âm tiết Việt thật (`lát`, `rét`, `sót`, `lít`, `hót`, `mót`, `cót`, `bét`, `tét`, `rút`, `trê`)
/// luôn được ưu tiên giữ tiếng Việt.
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

/// Các chữ cái ASCII không bao giờ xuất hiện trong âm tiết tiếng Việt chuẩn.
const NON_VIETNAMESE_LETTERS: [char; 4] = ['f', 'j', 'w', 'z'];

/// Các cụm phụ âm đầu phổ biến trong tiếng Anh/mã nguồn không thể mở đầu từ tiếng Việt.
const NON_VN_ONSETS: [&str; 16] = [
    "bl", "br", "cl", "cr", "dr", "fl", "fr", "gl", "gr", "pl", "pr", "sc", "sh", "sk", "sl", "st",
];

/// Trả về `true` nếu bộ đệm thô có dấu hiệu là từ phi tiếng Việt (URL, định danh mã nguồn,
/// cụm phụ âm bất hợp lệ) cần khôi phục nguyên văn ASCII.
#[must_use]
pub fn should_smart_restore(raw_ascii: &str, rendered: &str) -> bool {
    if raw_ascii.len() < 2 {
        return false;
    }

    // 1. Địa chỉ web / email / đường dẫn tệp / cờ CLI / ký hiệu mã nguồn.
    // Kiểm dấu `.` trên `rendered` để không khôi phục nhầm dấu nặng VIQR (`Vie^t.` → `Việt`).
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

    // 2. Kiểu viết camelCase hoặc chữ lẫn số (`useState`, `v2test`, `http2`).
    // Không bắt nhầm âm tiết Việt hợp lệ hoặc cặp đánh dấu 2 ký tự (`dD`→`đ`, `aA`→`â`).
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
    // 3. Chữ sau khi dựng vẫn còn chứa `f`, `j`, `w`, `z`.
    if lower_rendered
        .chars()
        .any(|c| NON_VIETNAMESE_LETTERS.contains(&c))
    {
        return true;
    }

    // 4. Cụm phụ âm đầu không tồn tại trong tiếng Việt.
    if NON_VN_ONSETS
        .iter()
        .any(|prefix| lower_rendered.starts_with(prefix))
    {
        return true;
    }

    // 5. Từ 3 phụ âm liên tiếp trở lên (ngoại trừ cụm hợp lệ `ngh`).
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

    // 6. Ngữ âm đơn tiết tiếng Việt: một âm tiết không bao giờ có 2 cụm nguyên âm tách nhau bởi phụ âm (`V + C+ + V`).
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

    // 7. Phụ âm cuối bất hợp lệ sau cụm nguyên âm chính:
    //    Tiếng Việt chỉ có các âm cuối `c`, `ch`, `m`, `n`, `ng`, `nh`, `p`, `t`.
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
        // Cho phép các lỗi đảo/lặp âm cuối tiếng Việt (`địhn`, `khôgn`, `tấtt`) đi tới bộ tự sửa ở dấu cách.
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

    // 8. Các cặp nguyên âm không thể xuất hiện trong tiếng Việt (`ae`, `ea`, `ee`, `ou`, `ey`, `oy`, `ii`, `yy`, `iy`, `yi`).
    //    Riêng `uu` được chừa lại giữa từ để gõ tự do `luuw`/`cuuws` → `lưu`/`cứu`.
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

    // 8b. Không có vần 3 nguyên âm tiếng Việt nào mở đầu bằng `a` hoặc `e` (`aoa` trong `baroa`, `eau` trong `beauty`).
    for win in lower_chars.windows(3) {
        if let (Some((b0, _, _)), Some(_), Some(_)) = (
            decompose_vowel(win[0]),
            decompose_vowel(win[1]),
            decompose_vowel(win[2]),
        ) {
            if matches!(b0.to_ascii_lower(), 'a' | 'e') {
                return true;
            }
        }
    }

    false
}

/// Tra cứu ranh giới từ trong bộ lọc Bloom tiếng Anh/kỹ thuật offline (`O(1)`).
/// Mọi âm tiết tiếng Việt hợp lệ đều được bảo vệ khỏi nhận nhầm, trừ danh sách `EXACT_EN_PRIORITY`.
#[must_use]
pub fn is_english_exception_word(raw_ascii: &str, rendered: &str) -> bool {
    if raw_ascii.len() < 2 || !raw_ascii.is_ascii() {
        return false;
    }
    let lower = raw_ascii.to_ascii_lowercase();
    if EXACT_EN_PRIORITY.binary_search(&lower.as_str()).is_ok() {
        return true;
    }
    // Các viết tắt IN HOA 2-3 chữ tiếng Anh rất hay gặp nhưng trùng âm tiết Việt hiếm khi viết hoa đứng riêng.
    if matches!(
        raw_ascii,
        "OS" | "US" | "IS" | "AS" | "OF" | "IF" | "OR" | "GIF" | "EOF"
    ) {
        return true;
    }
    // `war`/`wax` khi bật `w -> ư` tạo ra `ửa`/`ữa` trùng âm tiết hiếm trong từ điển.
    if matches!(lower.as_str(), "war" | "wax") {
        return true;
    }
    // Từ camelCase (chữ đầu thường, có chữ hoa ở giữa kèm chữ thường phía sau như `reSet`, `toSet`, `doDon`)
    // luôn là định danh lập trình; vẫn chừa phím dấu chạm Shift cuối từ như `thoangR` -> `thoảng`.
    if raw_ascii.len() >= 4
        && raw_ascii.as_bytes()[0].is_ascii_lowercase()
        && raw_ascii.as_bytes()[1..]
            .windows(2)
            .any(|w| w[0].is_ascii_uppercase() && w[1].is_ascii_lowercase())
    {
        return true;
    }
    if is_valid_vietnamese_syllable(rendered) {
        return false;
    }
    is_common_english_exception(raw_ascii)
}

/// Kiểm tra chuỗi ASCII có cặp phím dấu đôi (`ff`, `rr`, `ss`, `xx`, `jj`) đứng ngay trước nguyên âm
/// tiếng Anh hay không (vd `buffer`, `error`, `coffee`, `message`, `sorry`, `worry`, `issue`).
fn has_english_double_tone_key_before_vowel(raw: &str) -> bool {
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

/// Từ ghép "off…" và "affront" (26/12): "ff" đứng trước phụ âm nên không lọt luật chữ đôi trước nguyên
/// âm, từ điển lại thiếu từ hoặc nhận nhầm bản mất chữ. So đầu từ để bao cả "offloading", "offsides".
const DOUBLED_F_WORDS: [&str; 10] = [
    "affront",
    "offline",
    "offload",
    "offpeak",
    "offroad",
    "offscreen",
    "offshor",
    "offside",
    "offsite",
    "offstag",
];

/// `true` khi hoàn tác dấu Telex đã nuốt một chữ của từ tiếng Anh và phải trả lại chữ thô.
/// Chỉ xét đoạn chữ cái đầu: "pass." hay "pass_id" phải cho cùng kết quả với "pass" rồi dấu cách.
pub(crate) fn swallowed_english_double(raw: &str, rendered: &str) -> bool {
    if !raw.is_ascii() || !rendered.is_ascii() {
        return false;
    }
    let head_len = |s: &str| {
        s.find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(s.len())
    };
    let (raw, raw_tail) = raw.split_at(head_len(raw));
    let (word, tail) = rendered.split_at(head_len(rendered));
    if raw_tail != tail || raw.len() < 4 || raw.len() != word.len() + 1 {
        return false;
    }
    let lower = raw.to_ascii_lowercase();
    DOUBLED_F_WORDS.iter().any(|w| lower.starts_with(w))
        || has_english_double_tone_key_before_vowel(raw)
        || (!is_common_english_exception(word) && is_common_english_exception(raw))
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
