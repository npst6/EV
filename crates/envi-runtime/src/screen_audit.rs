// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Tự đối chiếu chữ trên màn hình với chữ EnVi định gõ — 100% trong RAM.
//!
//! Quy tắc bảo mật tuyệt đối (cam kết với người dùng):
//! - Chỉ so sánh tạm trong RAM và lập tức vứt bỏ cả hai chuỗi chữ sau khi phân loại.
//! - Chỉ ghi nhận 3 trường siêu dữ liệu: **thời điểm (`timestamp_unix`)**, **loại lỗi (`MismatchKind`)**
//!   và **tên ứng dụng (`app_id`)**. Tuyệt đối KHÔNG BAO GIỜ lưu hay ghi ra đĩa bất kỳ ký tự nào người dùng gõ.

use std::collections::VecDeque;

/// Giới hạn số bản ghi lỗi lưu trong vòng đệm RAM.
const MAX_AUDIT_ENTRIES: usize = 128;

/// Phân loại sai lệch giữa chữ EnVi định gõ và chữ thực tế xuất hiện trên màn hình.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MismatchKind {
    /// Mất dấu tiếng Việt (EnVi định gõ chữ có dấu nhưng màn hình chỉ có chữ ASCII thô).
    DiacriticLost,
    /// Lặp chữ / thừa ký tự (ví dụ lỗi thanh địa chỉ `"dđ"` hoặc `"tốtoos"` do macOS thả phím trễ).
    DuplicatedChars,
    /// Mất chữ / thiếu ký tự (một phần phím chèn bị ứng dụng nuốt mất).
    DroppedChars,
    /// Sai lệch khác (đảo thứ tự hoặc ký tự khác nhau cùng độ dài).
    OtherMismatch,
}

impl MismatchKind {
    /// Mã định danh ngắn gọn (không chứa văn bản người dùng) dùng để ghi vào nhật ký sự kiện.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::DiacriticLost => "mat-dau",
            Self::DuplicatedChars => "lap-chu",
            Self::DroppedChars => "mat-chu",
            Self::OtherMismatch => "sai-khac",
        }
    }
}

/// Một bản ghi sự cố sai lệch — cấu trúc kiểu dữ liệu đảm bảo không thể chứa chữ người dùng gõ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenAuditEvent {
    pub timestamp_unix: u64,
    pub kind: MismatchKind,
    pub app_id: String,
}

impl ScreenAuditEvent {
    /// Định dạng 1 dòng nhật ký gọn: `<unix_ts> tu-doi-chieu-<loai> <app_id>`.
    #[must_use]
    pub fn format_line(&self) -> String {
        format!(
            "{} tu-doi-chieu-{} {}",
            self.timestamp_unix,
            self.kind.code(),
            self.app_id
        )
    }
}

/// Tách từ cuối cùng ngay sát trước con trỏ trong đoạn văn bản đọc từ màn hình (chỉ dùng tạm trong RAM).
/// Hỗ trợ dấu câu đứng cuối (`"tiếng."`) và giữ nguyên dấu tổ hợp NFD (`\u{0300}..\u{036F}`) trên macOS.
fn trailing_word(screen_before_caret: &str) -> &str {
    let trimmed = screen_before_caret.trim_end_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '"' | '\''
            )
    });
    let is_word_char = |c: char| c.is_alphanumeric() || ('\u{0300}'..='\u{036F}').contains(&c);
    let start = trimmed
        .char_indices()
        .rev()
        .find(|(_, c)| !is_word_char(*c))
        .map_or(0, |(idx, c)| idx + c.len_utf8());
    &trimmed[start..]
}

/// Đếm số ký tự nền (bỏ qua dấu tổ hợp NFD `\u{0300}..\u{036F}`) để so độ dài đúng trên macOS.
fn base_char_count(s: &str) -> usize {
    s.chars()
        .filter(|c| !('\u{0300}'..='\u{036F}').contains(c))
        .count()
}

/// So sánh chữ EnVi định gõ (`expected_word`) với chữ thực tế đứng trước con trỏ (`screen_before_caret`)
/// hoàn toàn trong RAM. Trả về `None` nếu khớp hoặc dữ liệu không đủ để kết luận.
#[must_use]
pub fn compare_screen_word(expected_word: &str, screen_before_caret: &str) -> Option<MismatchKind> {
    let expected = expected_word.trim();
    if expected.is_empty() || expected.chars().count() > 64 {
        return None;
    }
    let actual = trailing_word(screen_before_caret);
    if actual.is_empty() || actual.chars().count() > 96 {
        return None;
    }
    if actual == expected {
        return None;
    }
    // Bỏ qua nếu ứng dụng đã tự động đổi hoa/thường chữ đầu câu mà nội dung vẫn đúng.
    if actual.to_lowercase() == expected.to_lowercase() {
        return None;
    }
    let exp_len = base_char_count(expected);
    let act_len = base_char_count(actual);
    // Nếu chuỗi màn hình dùng NFD có dấu tổ hợp với cùng số ký tự nền, không báo động giả.
    let actual_has_nfd = actual
        .chars()
        .any(|c| ('\u{0300}'..='\u{036F}').contains(&c));
    if actual_has_nfd && act_len == exp_len {
        return None;
    }

    if !expected.is_ascii() && actual.is_ascii() {
        return Some(MismatchKind::DiacriticLost);
    }
    if act_len > exp_len {
        return Some(MismatchKind::DuplicatedChars);
    }
    if act_len < exp_len {
        return Some(MismatchKind::DroppedChars);
    }
    Some(MismatchKind::OtherMismatch)
}

/// Vòng đệm ghi nhận siêu dữ liệu sai lệch trong RAM (tối đa 128 mục, 0 ký tự người dùng).
#[derive(Debug, Default, Clone)]
pub struct ScreenMismatchLog {
    entries: VecDeque<ScreenAuditEvent>,
}

impl ScreenMismatchLog {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(MAX_AUDIT_ENTRIES),
        }
    }

    /// Đối chiếu trong RAM và chỉ ghi lại `(timestamp_unix, kind, app_id)` nếu phát hiện sai lệch.
    pub fn record_comparison(
        &mut self,
        app_id: &str,
        expected_word: &str,
        screen_before_caret: &str,
        timestamp_unix: u64,
    ) -> Option<MismatchKind> {
        let kind = compare_screen_word(expected_word, screen_before_caret)?;
        if self.entries.len() >= MAX_AUDIT_ENTRIES {
            self.entries.pop_front();
        }
        // Làm sạch tên app để không chứa ký tự xuống dòng.
        let safe_app: String = app_id
            .chars()
            .filter(|c| !c.is_control() && !c.is_whitespace())
            .take(96)
            .collect();
        self.entries.push_back(ScreenAuditEvent {
            timestamp_unix,
            kind,
            app_id: if safe_app.is_empty() {
                "unknown".to_owned()
            } else {
                safe_app
            },
        });
        Some(kind)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn entries(&self) -> &VecDeque<ScreenAuditEvent> {
        &self.entries
    }

    /// Xuất báo cáo dạng văn bản chỉ gồm giờ, loại lỗi và tên app (tuyệt đối không có chữ đã gõ).
    #[must_use]
    pub fn format_report(&self) -> String {
        let mut out = String::new();
        for ev in &self.entries {
            out.push_str(&ev.format_line());
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_diacritic_lost_duplicated_dropped_and_exact_match() {
        assert_eq!(compare_screen_word("tiếng", "xin chào tiếng "), None);
        assert_eq!(compare_screen_word("tiếng", "xin chào tiếng."), None);
        // NFD trên macOS (e + ^ + sắc) cùng độ dài nền không được báo động giả.
        assert_eq!(compare_screen_word("tiếng", "tie\u{0302}\u{0301}ng "), None);
        assert_eq!(
            compare_screen_word("tiếng", "xin chào tiengs."),
            Some(MismatchKind::DiacriticLost)
        );
        assert_eq!(
            compare_screen_word("đã", "dđã"),
            Some(MismatchKind::DuplicatedChars)
        );
        assert_eq!(
            compare_screen_word("việt", "việ"),
            Some(MismatchKind::DroppedChars)
        );
        assert_eq!(
            compare_screen_word("việt", "vịêt"),
            Some(MismatchKind::OtherMismatch)
        );
    }

    #[test]
    fn report_never_contains_any_user_typed_characters() {
        let mut log = ScreenMismatchLog::new();
        let secret_expected = "mậtKhẩuBíMật";
        let secret_actual = "matKhauBiMat";
        let kind = log.record_comparison(
            "com.google.Chrome",
            secret_expected,
            secret_actual,
            1_735_171_200,
        );
        assert_eq!(kind, Some(MismatchKind::DiacriticLost));
        let report = log.format_report();
        assert!(report.contains("1735171200 tu-doi-chieu-mat-dau com.google.Chrome"));
        assert!(!report.contains("mật"));
        assert!(!report.contains("Khẩu"));
        assert!(!report.contains("matKhau"));
    }
}
