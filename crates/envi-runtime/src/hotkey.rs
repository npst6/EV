//! Phím chuyển Việt – Anh dùng chung cho Windows, macOS, Linux.

/// Cross-platform `V <-> E` global toggle hotkey presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleHotkey {
    /// `Ctrl + Shift` (modifier-only tap) — familiar default on Windows/macOS.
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
    /// Parse a serialized hotkey string (case-insensitive) from `config.json`.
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

    /// Canonical config string representation.
    pub fn as_config_str(self) -> &'static str {
        match self {
            Self::AltZ => "alt+z",
            Self::CtrlShiftZ => "ctrl+shift+z",
            Self::CtrlShiftE => "ctrl+shift+e",
            Self::CtrlAltE => "ctrl+alt+e",
            Self::CtrlShift => "ctrl+shift",
        }
    }

    /// Human-readable label shown in tray menus and tooltips.
    pub fn label(self) -> &'static str {
        match self {
            Self::AltZ => "Alt+Z",
            Self::CtrlShiftZ => "Ctrl+Shift+Z",
            Self::CtrlShiftE => "Ctrl+Shift+E",
            Self::CtrlAltE => "Ctrl+Alt+E",
            Self::CtrlShift => "Ctrl+Shift",
        }
    }

    /// Check whether a key-down event with `(ctrl, alt, shift, ascii_lower)` triggers this hotkey.
    ///
    /// Note: `AltZ` also accepts `Ctrl+Shift+Z` as a safe secondary shortcut on Windows/Linux
    /// so existing users never lose muscle memory.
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
