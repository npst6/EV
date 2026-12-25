// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Bộ tự sửa lỗi gõ nhanh tiếng Việt xác định (không phụ thuộc ngoài).
//!
//! Chỉ chạy trên các từ đã có dấu tiếng Việt (`!word.is_ascii()`) để tuyệt đối không làm biến dạng
//! từ tiếng Anh, tên biến mã nguồn hay địa chỉ web.

use crate::tables::{
    compose_vowel, decompose_vowel, is_vn_alpha, is_vn_upper, vn_to_lower_char, Tone, VowelBase,
};
use crate::vn_dict_generated::is_valid_vietnamese_syllable;

/// Giữ nguyên kiểu chữ hoa/thường của ký tự mẫu `template` áp lên `lower_target`.
fn match_case(template: char, lower_target: char) -> char {
    if is_vn_upper(template) {
        lower_target.to_ascii_uppercase()
    } else {
        lower_target
    }
}

/// Tự sửa các lỗi gõ nhanh & chính tả tiếng Việt rõ ràng khi kết thúc từ:
/// 1. Ký tự trùng lặp liền nhau (`tấtt` → `tất`, `kkhông` → `không`, `nàyy` → `này`).
/// 2. Nguyên âm có dấu kèm nguyên âm gốc trơn phía sau (`luôon` → `luôn`, `tiếeng` → `tiếng`).
/// 3. Đảo phụ âm đầu 2 chữ (`ht`→`th`, `hc`→`ch`, `hk`→`kh`, `hn`→`nh`, `hp`→`ph`, `gn`→`ng`, `hg`→`gh`, `rt`→`tr`, `uq`→`qu`, `ig`→`gi`).
/// 4. Đảo phụ âm cuối 2 chữ (`hn`→`nh`, `gn`→`ng`, `hc`→`ch`).
/// 5. Luật chính tả `g/gh`, `ng/ngh`, `c/k` trước nguyên âm hàng trước (`e/ê/i`) và sau (`a/o/u`).
/// 6. Thiếu mũ/móc trước âm cuối (`viẹt` → `việt`, `đuợc` → `được`).
///
/// Trả về `Some(corrected)` nếu sửa ra âm tiết tiếng Việt hợp lệ, ngược lại trả `None`.
#[must_use]
pub fn autocorrect_vietnamese_word(word: &str) -> Option<String> {
    if word.len() < 2 || word.is_ascii() {
        return None;
    }
    if !word.chars().all(is_vn_alpha) {
        return None;
    }
    // Không bao giờ sửa từ đã là âm tiết tiếng Việt hợp lệ trong từ điển.
    if is_valid_vietnamese_syllable(word) {
        return None;
    }

    let mut chars: Vec<char> = Vec::with_capacity(word.chars().count() + 1);

    // Bước 1 & 2: gộp chữ trùng liền nhau và nguyên âm có dấu + nguyên âm trơn cùng gốc.
    for ch in word.chars() {
        if let Some(&prev) = chars.last() {
            if vn_to_lower_char(prev) == vn_to_lower_char(ch) {
                continue;
            }
            if let (Some((pb, _, _)), Some((cb, ct, _))) =
                (decompose_vowel(prev), decompose_vowel(ch))
            {
                // Bảo toàn vần `ưu` hợp lệ của tiếng Việt (`ưu`, `lưu`, `cứu`, `mưu`, `hưu`, `sưu`, `tựu`, `cừu`).
                if pb.has_diacritic()
                    && pb != crate::tables::VowelBase::UHorn
                    && !cb.has_diacritic()
                    && ct == Tone::None
                    && pb.to_ascii_lower() == cb.to_ascii_lower()
                {
                    continue;
                }
            }
        }
        chars.push(ch);
    }

    // Bước 3: sửa phụ âm đầu 2 chữ bị gõ đảo thứ tự (không cặp nào trong số này mở đầu từ Việt thật).
    if chars.len() >= 3 {
        let a = chars[0];
        let b = chars[1];
        let al = a.to_ascii_lowercase();
        let bl = b.to_ascii_lowercase();
        let onset_swap = match (al, bl) {
            ('h', 't') => Some(('t', 'h')),
            ('h', 'c') => Some(('c', 'h')),
            ('h', 'k') => Some(('k', 'h')),
            ('h', 'n') => Some(('n', 'h')),
            ('h', 'p') => Some(('p', 'h')),
            ('g', 'n') => Some(('n', 'g')),
            ('h', 'g') => Some(('g', 'h')),
            ('r', 't') => Some(('t', 'r')),
            ('u', 'q') => Some(('q', 'u')),
            ('i', 'g') => Some(('g', 'i')),
            _ => None,
        };
        if let Some((na, nb)) = onset_swap {
            chars[0] = match_case(a, na);
            chars[1] = match_case(b, nb);
        }
    }

    // Bước 4: sửa phụ âm cuối 2 chữ bị gõ đảo (`hn` → `nh`, `gn` → `ng`, `hc` → `ch`).
    let len = chars.len();
    if len >= 3 {
        let a = chars[len - 2];
        let b = chars[len - 1];
        let al = a.to_ascii_lowercase();
        let bl = b.to_ascii_lowercase();
        let coda_swap = match (al, bl) {
            ('h', 'n') => Some(('n', 'h')),
            ('g', 'n') => Some(('n', 'g')),
            ('h', 'c') => Some(('c', 'h')),
            _ => None,
        };
        if let Some((na, nb)) = coda_swap {
            chars[len - 2] = match_case(a, na);
            chars[len - 1] = match_case(b, nb);
        }
    }

    // Bước 5: áp dụng luật chính tả `g/gh`, `ng/ngh`, `c/k` trước nguyên âm trước (`e, ê, i, y`) và sau (`a, o, u`).
    if chars.len() >= 2 {
        let c0 = chars[0].to_ascii_lowercase();
        let c1 = chars[1].to_ascii_lowercase();
        // `ng` + `e/ê/i` → `ngh` (`ngĩ` → `nghĩ`, `Ngĩ` → `Nghĩ`, `NGĨ` → `NGHĨ`)
        if chars.len() >= 3
            && c0 == 'n'
            && c1 == 'g'
            && decompose_vowel(chars[2])
                .is_some_and(|(vb, _, _)| matches!(vb.to_ascii_lower(), 'e' | 'i'))
        {
            let h_char = match_case(chars[2], 'h');
            chars.insert(2, h_char);
        } else if c0 == 'g'
            && decompose_vowel(chars[1]).is_some_and(|(vb, _, _)| vb.to_ascii_lower() == 'e')
        {
            // `g` + `e/ê` → `gh` (`gế` → `ghế`, `Gế` → `Ghế`, `GẾ` → `GHẾ`)
            let h_char = match_case(chars[1], 'h');
            chars.insert(1, h_char);
        } else if chars.len() >= 4
            && c0 == 'n'
            && c1 == 'g'
            && chars[2].eq_ignore_ascii_case(&'h')
            && decompose_vowel(chars[3])
                .is_some_and(|(vb, _, _)| matches!(vb.to_ascii_lower(), 'a' | 'o' | 'u'))
        {
            // `ngh` + `a/o/u` → `ng` (`nghày` → `ngày`, `nghười` → `người`)
            chars.remove(2);
        } else if chars.len() >= 3
            && c0 == 'g'
            && c1 == 'h'
            && decompose_vowel(chars[2])
                .is_some_and(|(vb, _, _)| matches!(vb.to_ascii_lower(), 'a' | 'o' | 'u'))
        {
            // `gh` + `a/o/u` → `g` (`ghà` → `gà`, `ghỗ` → `gỗ`)
            chars.remove(1);
        } else if !is_vn_upper(chars[0])
            && c0 == 'c'
            && decompose_vowel(chars[1])
                .is_some_and(|(vb, _, _)| matches!(vb.to_ascii_lower(), 'e' | 'i' | 'y'))
        {
            // `c` + `e/ê/i/y` → `k` (`cế` → `kế`, `ciếm` → `kiếm`; bỏ qua tên riêng viết hoa)
            chars[0] = match_case(chars[0], 'k');
        } else if !is_vn_upper(chars[0])
            && c0 == 'k'
            && decompose_vowel(chars[1])
                .is_some_and(|(vb, _, _)| matches!(vb.to_ascii_lower(), 'a' | 'o' | 'u'))
        {
            // `k` + `a/ă/â/o/ô/ơ/u/ư` → `c` (`kó` → `có`, `ká` → `cá`; bỏ qua tên riêng viết hoa)
            chars[0] = match_case(chars[0], 'c');
        }
    }

    // Bước 6: "iê", "yê", "ươ" đứng trước âm cuối luôn đủ mũ, đủ móc. "giẹp", "quở" là phụ âm đầu "gi", "qu".
    for i in 1..chars.len().saturating_sub(1) {
        let (Some((first, first_tone, first_upper)), Some((second, tone, upper))) =
            (decompose_vowel(chars[i - 1]), decompose_vowel(chars[i]))
        else {
            continue;
        };
        let onset = i.checked_sub(2).map(|j| chars[j].to_ascii_lowercase());
        match (first, second) {
            // `yê` đứng đầu từ (`yến`, `yếu`, `yếm`) có `i == 1`, vẫn cần thêm mũ `ê` trước âm cuối.
            (VowelBase::I | VowelBase::Y, VowelBase::E)
                if (i > 1 || first == VowelBase::Y) && onset != Some('g') =>
            {
                chars[i] = compose_vowel(VowelBase::ECirc, tone, upper);
            }
            (VowelBase::U, VowelBase::OHorn) | (VowelBase::UHorn, VowelBase::O)
                if onset != Some('q') =>
            {
                chars[i - 1] = compose_vowel(VowelBase::UHorn, first_tone, first_upper);
                chars[i] = compose_vowel(VowelBase::OHorn, tone, upper);
            }
            _ => {}
        }
    }

    let corrected: String = chars.into_iter().collect();
    // Hậu kiểm: chỉ nhận bản sửa nếu kết quả nằm trong từ điển âm tiết Việt để không làm hỏng tên riêng.
    if corrected != word && is_valid_vietnamese_syllable(&corrected) {
        Some(corrected)
    } else {
        None
    }
}
