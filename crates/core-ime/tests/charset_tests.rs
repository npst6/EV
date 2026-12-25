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
