// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Tệp gõ tắt để chép giữa các máy: mỗi dòng `từ tắt:nội dung`, giống hệt bản Mac.

use std::collections::BTreeMap;

pub const MAX_BYTES: u64 = 1_000_000;

/// Dòng trống hoặc bắt đầu bằng `#` bỏ qua. Nhận cả dấu `=` vì ô soạn của bản Windows cũ dùng nó.
pub fn parse(text: &str) -> BTreeMap<String, String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(':').or_else(|| line.split_once('=')))
        .map(|(key, value)| (key.trim(), value.trim()))
        .filter(|(key, value)| !key.is_empty() && !value.is_empty())
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

pub fn format(macros: &BTreeMap<String, String>) -> String {
    macros
        .iter()
        .map(|(key, value)| format!("{key}:{}\r\n", one_line(value)))
        .collect()
}

pub fn one_line(text: &str) -> String {
    text.split(['\r', '\n'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Từ trùng lấy theo tệp nhập vào. Tệp chỉ có một dòng mỗi mục, nên mục nhiều dòng mà chữ
/// không đổi thì giữ bản đang có, nhập lại tệp vừa xuất không được làm mất chỗ xuống dòng.
pub fn merge(current: &mut BTreeMap<String, String>, incoming: BTreeMap<String, String>) {
    for (key, value) in incoming {
        let unchanged = current
            .get(&key)
            .is_some_and(|old| one_line(old).trim() == value);
        if !unchanged {
            current.insert(key, value);
        }
    }
}
