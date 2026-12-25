// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Chữ Việt / Anh. Mỗi câu khai báo cả hai bản cạnh nhau để không thể quên một bên.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Vi,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text {
    vi: &'static str,
    en: &'static str,
}

pub const fn text(vi: &'static str, en: &'static str) -> Text {
    Text { vi, en }
}

impl Text {
    pub const fn get(self, lang: Lang) -> &'static str {
        match lang {
            Lang::Vi => self.vi,
            Lang::En => self.en,
        }
    }
}

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn current() -> Lang {
    if english() {
        Lang::En
    } else {
        Lang::Vi
    }
}

/// Chữ theo ngôn ngữ đang chọn, dùng cho khay và thông báo.
pub fn tr(vi: &'static str, en: &'static str) -> &'static str {
    text(vi, en).get(current())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_between_vietnamese_and_english_text() {
        let prev = english();
        set_english(false);
        assert!(!english());
        assert_eq!(current(), Lang::Vi);
        assert_eq!(text("Tiếng Việt", "English").get(Lang::Vi), "Tiếng Việt");
        assert_eq!(tr("Bật", "On"), "Bật");

        set_english(true);
        assert!(english());
        assert_eq!(current(), Lang::En);
        assert_eq!(text("Tiếng Việt", "English").get(Lang::En), "English");
        assert_eq!(tr("Bật", "On"), "On");

        set_english(prev);
    }
}
