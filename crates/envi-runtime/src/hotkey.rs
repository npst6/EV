//! Phím chuyển Việt – Anh dùng chung cho Windows, macOS, Linux.

/// Các tổ hợp phím tắt chuyển `V <-> E` dùng chung đa nền tảng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleHotkey {
    /// `Ctrl + Shift` (bấm rồi thả phím bổ trợ) — mặc định quen thuộc trên Windows/macOS.
    CtrlShift,
    /// `Alt + Z` (Windows/Linux) / `Option + Z` (macOS).
    AltZ,
    /// `Ctrl + Shift + Z`.
    CtrlShiftZ,
    /// `Ctrl + Shift + E`.
    CtrlShiftE,
    /// `Ctrl + Alt + E` / `Ctrl + Option + E`.
    CtrlAltE,
}

impl ToggleHotkey {
    /// Đọc chuỗi phím tắt từ `config.json` (không phân biệt chữ hoa/thường).
    pub fn from_config_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "alt+z" | "opt+z" => Self::AltZ,
            "ctrl+shift+z" => Self::CtrlShiftZ,
            "ctrl+shift+e" => Self::CtrlShiftE,
            "ctrl+opt+e" | "ctrl+alt+e" => Self::CtrlAltE,
            "ctrl+shift" => Self::CtrlShift,
            _ => Self::CtrlShift,
        }
    }

    /// Chuỗi chuẩn hóa để lưu vào tệp cấu hình.
    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::AltZ => "alt+z",
            Self::CtrlShiftZ => "ctrl+shift+z",
            Self::CtrlShiftE => "ctrl+shift+e",
            Self::CtrlAltE => "ctrl+alt+e",
            Self::CtrlShift => "ctrl+shift",
        }
    }

    /// Nhãn dễ đọc hiển thị trên menu khay hệ thống và chú giải.
    pub fn label(self) -> &'static str {
        match self {
            Self::AltZ => "Alt+Z",
            Self::CtrlShiftZ => "Ctrl+Shift+Z",
            Self::CtrlShiftE => "Ctrl+Shift+E",
            Self::CtrlAltE => "Ctrl+Alt+E",
            Self::CtrlShift => "Ctrl+Shift",
        }
    }

    /// Kiểm tra phím vừa nhấn `(ctrl, alt, shift, ascii_lower)` có khớp phím tắt này không.
    ///
    /// Ghi chú: `AltZ` vẫn nhận thêm `Ctrl+Shift+Z` làm phím dự phòng trên Windows/Linux
    /// để người dùng quen tay không bị hụt.
    pub fn matches_key(self, ctrl: bool, alt: bool, shift: bool, ascii_lower: u8) -> bool {
        match self {
            Self::AltZ => {
                (alt && !ctrl && !shift && ascii_lower == b'z')
                    || (ctrl && shift && !alt && ascii_lower == b'z')
            }
            Self::CtrlShiftZ => ctrl && shift && !alt && ascii_lower == b'z',
            Self::CtrlShiftE => ctrl && shift && !alt && ascii_lower == b'e',
            Self::CtrlAltE => ctrl && alt && !shift && ascii_lower == b'e',
            Self::CtrlShift => false,
        }
    }
}
