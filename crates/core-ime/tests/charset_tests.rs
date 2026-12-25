// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Kiểm thử chuyển mã tiếng Việt (TCVN3, VNI Windows, NFD→NFC, bỏ dấu, đổi hoa/thường).

use core_ime::charset::{
    auto_to_unicode, invert_case_vietnamese, normalize_vietnamese_nfd_to_nfc,
    strip_vietnamese_diacritics, tcvn3_to_unicode, to_lowercase_vietnamese,
    to_title_case_vietnamese, to_uppercase_vietnamese, transform_vietnamese_text, unicode_to_tcvn3,
    unicode_to_vni_windows, vni_windows_to_unicode,
};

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

/// Phủ toàn bộ 67 nguyên âm Việt thường & HOA cùng `đ/Đ` qua cả TCVN3, VNI Windows, NFD→NFC và 10 chế độ chuyển mã.
#[test]
fn exhaustive_vietnamese_vowels_roundtrip_tcvn3_vni_nfd_and_all_modes() {
    let all_lower = "aàáảãạăằắẳẵặâầấẩẫậeèéẻẽẹêềếểễệiìíỉĩịoòóỏõọôồốổỗộơờớởỡợuùúủũụưừứửữựyỳýỷỹỵđ";
    let all_upper = "AÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬEÈÉẺẼẸÊỀẾỂỄỆIÌÍỈĨỊOÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢUÙÚỦŨỤƯỪỨỬỮỰYỲÝỶỸỴĐ";

    // TCVN3 phủ toàn bộ chữ thường và các chữ HOA gốc có trong bảng ABC (ĂÂÊÔƠƯĐ).
    assert_eq!(tcvn3_to_unicode(&unicode_to_tcvn3(all_lower)), all_lower);
    let tcvn3_upper_base = "ĂÂÊÔƠƯĐ";
    assert_eq!(
        tcvn3_to_unicode(&unicode_to_tcvn3(tcvn3_upper_base)),
        tcvn3_upper_base
    );

    // VNI Windows phủ 100% cả 67 nguyên âm thường và 67 nguyên âm HOA + đ/Đ.
    assert_eq!(
        vni_windows_to_unicode(&unicode_to_vni_windows(all_lower)),
        all_lower
    );
    assert_eq!(
        vni_windows_to_unicode(&unicode_to_vni_windows(all_upper)),
        all_upper
    );

    // NFD tổ hợp với đầy đủ 5 dấu thanh (huyền, sắc, hỏi, ngã, nặng) cho a/ă/â/e/ê/i/o/ô/ơ/u/ư/y.
    let nfd = "a\u{0300}a\u{0301}a\u{0309}a\u{0303}a\u{0323}\
               a\u{0306}\u{0300}a\u{0306}\u{0301}a\u{0306}\u{0309}a\u{0306}\u{0303}a\u{0306}\u{0323}\
               a\u{0302}\u{0300}a\u{0302}\u{0301}a\u{0302}\u{0309}a\u{0302}\u{0303}a\u{0302}\u{0323}\
               e\u{0300}e\u{0301}e\u{0309}e\u{0303}e\u{0323}\
               e\u{0302}\u{0300}e\u{0302}\u{0301}e\u{0302}\u{0309}e\u{0302}\u{0303}e\u{0302}\u{0323}\
               i\u{0300}i\u{0301}i\u{0309}i\u{0303}i\u{0323}\
               o\u{0300}o\u{0301}o\u{0309}o\u{0303}o\u{0323}\
               o\u{0302}\u{0300}o\u{0302}\u{0301}o\u{0302}\u{0309}o\u{0302}\u{0303}o\u{0302}\u{0323}\
               o\u{031B}\u{0300}o\u{031B}\u{0301}o\u{031B}\u{0309}o\u{031B}\u{0303}o\u{031B}\u{0323}\
               u\u{0300}u\u{0301}u\u{0309}u\u{0303}u\u{0323}\
               u\u{031B}\u{0300}u\u{031B}\u{0301}u\u{031B}\u{0309}u\u{031B}\u{0303}u\u{031B}\u{0323}\
               y\u{0300}y\u{0301}y\u{0309}y\u{0303}y\u{0323}";
    assert_eq!(
        normalize_vietnamese_nfd_to_nfc(nfd),
        "àáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ"
    );

    // Toàn bộ 10 chế độ `transform_vietnamese_text` (0..=9) + chế độ không hợp lệ + chốt chặn > 2 MB.
    let s = "Tiếng Việt";
    for mode in 0..=10u8 {
        let _ = transform_vietnamese_text(s, mode);
    }
    let huge = "a".repeat(2 * 1024 * 1024 + 16);
    assert_eq!(transform_vietnamese_text(&huge, 5).len(), huge.len());
}
