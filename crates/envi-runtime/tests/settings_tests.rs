// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Lưu cài đặt không được làm hỏng gõ tắt; nhận đúng bộ gõ khác trên Windows.

use envi_runtime::{format_macro_lines, is_rival_ime_exe, merge_macro_lines};
use std::collections::BTreeMap;

#[test]
fn saving_untouched_macros_keeps_line_breaks() {
    let old = BTreeMap::from([
        ("dc".to_owned(), "Số 1\r\nHà Nội".to_owned()),
        ("ko".to_owned(), "không".to_owned()),
    ]);
    assert_eq!(merge_macro_lines(&format_macro_lines(&old), &old), old);
    let edited = merge_macro_lines("dc = Huế\r\nko = không", &old);
    assert_eq!(edited["dc"], "Huế");
}

#[test]
fn only_known_input_methods_are_rivals() {
    assert!(is_rival_ime_exe("VnKey.exe"));
    assert!(is_rival_ime_exe("VNKEY64.EXE"));
    assert!(is_rival_ime_exe("VnKeyArm64.exe"));
    for safe in [
        "EnVi.exe",
        "explorer.exe",
        "VietBank.exe",
        "keyboard.exe",
        "",
    ] {
        assert!(!is_rival_ime_exe(safe), "{safe}");
    }
}
