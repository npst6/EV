// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Từng cài đặt trên cửa sổ: số hiệu điều khiển, đọc và đổi giá trị trong cấu hình.

use envi_runtime::{Appearance, EnViRuntimeConfig, ToggleHotkey, UiLanguage};
use ime_protocol::{InputMethod, RemoteCommitPolicy, TonePlacement};

use super::text::{text, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Typing,
    Macros,
    Apps,
    System,
    About,
}

impl Page {
    pub const ALL: [Self; 5] = [
        Self::Typing,
        Self::Macros,
        Self::Apps,
        Self::System,
        Self::About,
    ];

    pub const fn id(self) -> u16 {
        1901 + self as u16
    }

    pub fn from_id(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    pub const fn title(self) -> Text {
        match self {
            Self::Typing => text("Gõ phím", "Typing"),
            Self::Macros => text("Gõ tắt", "Macros"),
            Self::Apps => text("Ứng dụng", "Apps"),
            Self::System => text("Hệ thống", "System"),
            Self::About => text("Thông tin", "About"),
        }
    }

    /// Mã ký tự có trong cả Segoe Fluent Icons lẫn Segoe MDL2 Assets.
    pub const fn glyph(self) -> char {
        match self {
            Self::Typing => '\u{E765}',
            Self::Macros => '\u{E8D2}',
            Self::Apps => '\u{E71D}',
            Self::System => '\u{E713}',
            Self::About => '\u{E946}',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    Enabled,
    SwitchSound,
    ModernTone,
    SmartRestore,
    AutoCorrect,
    AutoCapitalize,
    QuickTyping,
    EscRestoreRaw,
    StandaloneW,
    FixAutocomplete,
    QuitRivals,
    MacroEnabled,
    MacroInEnglish,
    LaunchAtLogin,
}

impl Toggle {
    pub const ALL: [Self; 14] = [
        Self::Enabled,
        Self::SwitchSound,
        Self::ModernTone,
        Self::SmartRestore,
        Self::AutoCorrect,
        Self::AutoCapitalize,
        Self::QuickTyping,
        Self::EscRestoreRaw,
        Self::StandaloneW,
        Self::FixAutocomplete,
        Self::QuitRivals,
        Self::MacroEnabled,
        Self::MacroInEnglish,
        Self::LaunchAtLogin,
    ];

    /// 2001 và 2004 được `scripts/dev/test-windows-typing.ps1` gọi thẳng: không đổi.
    pub const fn id(self) -> u16 {
        match self {
            Self::Enabled => 2001,
            Self::ModernTone => 2004,
            Self::SmartRestore => 2005,
            Self::AutoCorrect => 2006,
            Self::MacroEnabled => 2011,
            Self::StandaloneW => 2016,
            Self::FixAutocomplete => 2018,
            Self::QuitRivals => 2023,
            Self::SwitchSound => 2030,
            Self::AutoCapitalize => 2031,
            Self::QuickTyping => 2032,
            Self::MacroInEnglish => 2033,
            Self::LaunchAtLogin => 2034,
            Self::EscRestoreRaw => 2035,
        }
    }

    pub fn from_id(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    fn field(self, cfg: &mut EnViRuntimeConfig) -> Option<&mut bool> {
        Some(match self {
            Self::Enabled => &mut cfg.vietnamese_enabled,
            Self::SwitchSound => &mut cfg.toggle_sound,
            Self::ModernTone => return None,
            Self::SmartRestore => &mut cfg.engine.smart_restore,
            Self::AutoCorrect => &mut cfg.engine.auto_correct,
            Self::AutoCapitalize => &mut cfg.engine.auto_capitalize,
            Self::QuickTyping => &mut cfg.engine.quick_typing,
            Self::EscRestoreRaw => &mut cfg.engine.esc_restore_raw,
            Self::StandaloneW => &mut cfg.engine.w_standalone_u_horn,
            Self::FixAutocomplete => &mut cfg.fix_autocomplete,
            Self::QuitRivals => &mut cfg.quit_rivals,
            Self::MacroEnabled => &mut cfg.macro_enabled,
            Self::MacroInEnglish => &mut cfg.macro_in_english,
            Self::LaunchAtLogin => &mut cfg.launch_at_login,
        })
    }

    pub const fn get(self, cfg: &EnViRuntimeConfig) -> bool {
        match self {
            Self::Enabled => cfg.vietnamese_enabled,
            Self::SwitchSound => cfg.toggle_sound,
            Self::ModernTone => matches!(cfg.engine.tone_placement, TonePlacement::Modern),
            Self::SmartRestore => cfg.engine.smart_restore,
            Self::AutoCorrect => cfg.engine.auto_correct,
            Self::AutoCapitalize => cfg.engine.auto_capitalize,
            Self::QuickTyping => cfg.engine.quick_typing,
            Self::EscRestoreRaw => cfg.engine.esc_restore_raw,
            Self::StandaloneW => cfg.engine.w_standalone_u_horn,
            Self::FixAutocomplete => cfg.fix_autocomplete,
            Self::QuitRivals => cfg.quit_rivals,
            Self::MacroEnabled => cfg.macro_enabled,
            Self::MacroInEnglish => cfg.macro_in_english,
            Self::LaunchAtLogin => cfg.launch_at_login,
        }
    }

    pub fn set(self, cfg: &mut EnViRuntimeConfig, on: bool) {
        if let Some(field) = self.field(cfg) {
            *field = on;
        } else {
            cfg.engine.tone_placement = if on {
                TonePlacement::Modern
            } else {
                TonePlacement::Classic
            };
        }
    }
}

/// Lựa chọn một trong nhiều.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Method,
    Hotkey,
    Remote,
    Appearance,
    Language,
    /// App đang mở, để thêm vào danh sách; không phải cài đặt được lưu.
    RunningApp,
}

const HOTKEYS: [ToggleHotkey; 5] = [
    ToggleHotkey::CtrlShift,
    ToggleHotkey::AltZ,
    ToggleHotkey::CtrlShiftZ,
    ToggleHotkey::CtrlShiftE,
    ToggleHotkey::CtrlAltE,
];
const METHODS: [InputMethod; 3] = [InputMethod::Telex, InputMethod::Vni, InputMethod::Viqr];
const REMOTES: [RemoteCommitPolicy; 2] = [
    RemoteCommitPolicy::PassThroughToRemote,
    RemoteCommitPolicy::LocalSafeCommit,
];
const APPEARANCES: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];
const LANGUAGES: [UiLanguage; 3] = [
    UiLanguage::Auto,
    UiLanguage::Vietnamese,
    UiLanguage::English,
];

fn position<T: PartialEq>(items: &[T], value: &T) -> usize {
    items.iter().position(|item| item == value).unwrap_or(0)
}

impl Choice {
    #[cfg(test)]
    pub const SAVED: [Self; 5] = [
        Self::Method,
        Self::Hotkey,
        Self::Remote,
        Self::Appearance,
        Self::Language,
    ];

    /// Danh sách xổ xuống có một số hiệu; kiểu các nút liền nhau thì mỗi nút cộng thêm thứ tự.
    pub const fn id(self) -> u16 {
        match self {
            Self::Method => 1910,
            Self::Appearance => 1930,
            Self::Hotkey => 2003,
            Self::Remote => 2024,
            Self::Language => 2025,
            Self::RunningApp => 2026,
        }
    }

    pub fn segment_from_id(id: u16) -> Option<(Self, usize)> {
        [Self::Method, Self::Appearance]
            .into_iter()
            .find(|c| (c.id()..c.id() + 3).contains(&id))
            .map(|c| (c, usize::from(id - c.id())))
    }

    pub fn dropdown_from_id(id: u16) -> Option<Self> {
        [Self::Hotkey, Self::Remote, Self::Language, Self::RunningApp]
            .into_iter()
            .find(|c| c.id() == id)
    }

    pub const fn options(self) -> &'static [Text] {
        const METHOD: &[Text] = &[
            text("Telex", "Telex"),
            text("VNI", "VNI"),
            text("VIQR", "VIQR"),
        ];
        const HOTKEY: &[Text] = &[
            text("Ctrl + Shift (Mặc định)", "Ctrl + Shift (Default)"),
            text("Alt + Z", "Alt + Z"),
            text("Ctrl + Shift + Z", "Ctrl + Shift + Z"),
            text("Ctrl + Shift + E", "Ctrl + Shift + E"),
            text("Ctrl + Alt + E", "Ctrl + Alt + E"),
        ];
        const REMOTE: &[Text] = &[
            text("Tự nhường máy từ xa", "Yield to remote IME"),
            text("Gõ trực tiếp từ máy này", "Type directly from here"),
        ];
        const APPEARANCE: &[Text] = &[
            text("Hệ thống", "System"),
            text("Sáng", "Light"),
            text("Tối", "Dark"),
        ];
        const LANGUAGE: &[Text] = &[
            text("Hệ thống", "System"),
            text("Tiếng Việt", "Tiếng Việt"),
            text("English", "English"),
        ];
        match self {
            Self::Method => METHOD,
            Self::Hotkey => HOTKEY,
            Self::Remote => REMOTE,
            Self::Appearance => APPEARANCE,
            Self::Language => LANGUAGE,
            Self::RunningApp => &[],
        }
    }

    pub fn get(self, cfg: &EnViRuntimeConfig) -> usize {
        match self {
            Self::Method => position(&METHODS, &cfg.engine.method),
            Self::Hotkey => position(&HOTKEYS, &cfg.toggle_hotkey),
            Self::Remote => position(&REMOTES, &cfg.engine.remote_policy),
            Self::Appearance => position(&APPEARANCES, &cfg.appearance),
            Self::Language => position(&LANGUAGES, &cfg.ui_language),
            Self::RunningApp => 0,
        }
    }

    pub fn set(self, cfg: &mut EnViRuntimeConfig, index: usize) {
        match self {
            Self::Method => assign(&mut cfg.engine.method, &METHODS, index),
            Self::Hotkey => assign(&mut cfg.toggle_hotkey, &HOTKEYS, index),
            Self::Remote => assign(&mut cfg.engine.remote_policy, &REMOTES, index),
            Self::Appearance => assign(&mut cfg.appearance, &APPEARANCES, index),
            Self::Language => assign(&mut cfg.ui_language, &LANGUAGES, index),
            Self::RunningApp => {}
        }
    }
}

fn assign<T: Copy>(slot: &mut T, items: &[T], index: usize) {
    if let Some(value) = items.get(index) {
        *slot = *value;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ImportMacros,
    ExportMacros,
    DeleteMacro,
    AddMacro,
    AddApp,
    AddHost,
    Elevate,
    CheckUpdates,
    ToTcvn3,
    ToUnicode,
    ToVni,
    SaveTyping,
}

impl Action {
    pub const ALL: [Self; 12] = [
        Self::ImportMacros,
        Self::ExportMacros,
        Self::DeleteMacro,
        Self::AddMacro,
        Self::AddApp,
        Self::AddHost,
        Self::Elevate,
        Self::CheckUpdates,
        Self::ToTcvn3,
        Self::ToUnicode,
        Self::ToVni,
        Self::SaveTyping,
    ];

    pub const fn id(self) -> u16 {
        2040 + self as u16
    }

    pub fn from_id(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    pub const fn label(self) -> Text {
        match self {
            Self::ImportMacros => text("Nhập…", "Import…"),
            Self::ExportMacros => text("Xuất…", "Export…"),
            Self::DeleteMacro => text("Xóa", "Delete"),
            Self::AddMacro | Self::AddApp | Self::AddHost => text("Thêm", "Add"),
            Self::Elevate => text("Mở lại với quyền này…", "Restart as Admin…"),
            Self::CheckUpdates => text("Kiểm tra", "Check Now"),
            Self::ToTcvn3 => text("Uni → TCVN3", "Uni → TCVN3"),
            Self::ToUnicode => text("TCVN3 → Uni", "TCVN3 → Uni"),
            Self::ToVni => text("Uni → VNI", "Uni → VNI"),
            Self::SaveTyping => text("Lưu đoạn vừa gõ", "Save last typing"),
        }
    }

    /// Nút chính tô màu nhấn; mỗi trang chỉ vài nút.
    pub const fn is_primary(self) -> bool {
        matches!(
            self,
            Self::AddMacro | Self::AddApp | Self::AddHost | Self::CheckUpdates
        )
    }
}

/// Ô nhập chữ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    MacroKey,
    MacroValue,
    Host,
}

impl Field {
    pub const ALL: [Self; 3] = [Self::MacroKey, Self::MacroValue, Self::Host];

    pub const fn id(self) -> u16 {
        2060 + self as u16
    }

    pub const fn hint(self) -> Text {
        match self {
            Self::MacroKey => text("Từ tắt (vd: vn)", "Shortcut (vn)"),
            Self::MacroValue => text(
                "Nội dung thay thế (vd: Việt Nam)",
                "Replacement (e.g. Việt Nam)",
            ),
            Self::Host => text(
                "Tên máy (vd: MAY-VAN-PHONG)",
                "Computer name (e.g. OFFICE-PC)",
            ),
        }
    }
}

/// Số mục hiện trên danh sách. Mỗi mục là một điều khiển thật của Windows, mà mỗi tiến trình chỉ
/// được khoảng 10.000 cái; phần dư vẫn dùng được khi gõ, chỉ không hiện ra để sửa.
pub const MAX_LISTED: usize = 500;

/// Mục trong danh sách; số hiệu = gốc + thứ tự.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Macro(usize),
    RemoveApp(usize),
    RemoveHost(usize),
}

impl Item {
    pub const fn id(self) -> u16 {
        let (base, index) = match self {
            Self::Macro(i) => (3000, i),
            Self::RemoveApp(i) => (4000, i),
            Self::RemoveHost(i) => (5000, i),
        };
        base + index as u16
    }

    pub fn from_id(id: u16) -> Option<Self> {
        let index = usize::from(id % 1000);
        if index >= MAX_LISTED {
            return None;
        }
        match id / 1000 {
            3 => Some(Self::Macro(index)),
            4 => Some(Self::RemoveApp(index)),
            5 => Some(Self::RemoveHost(index)),
            _ => None,
        }
    }
}
