//! Lựa chọn hiển thị của cửa sổ Cài đặt. Khóa và giá trị trong `config.json` trùng với bản Mac.

/// `uiLanguage`: "auto" | "vi" | "en".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiLanguage {
    #[default]
    Auto,
    Vietnamese,
    English,
}

impl UiLanguage {
    /// Giá trị lạ coi như theo hệ thống, giống bản Mac.
    pub fn from_config_str(raw: &str) -> Self {
        match raw {
            "vi" => Self::Vietnamese,
            "en" => Self::English,
            _ => Self::Auto,
        }
    }

    pub const fn as_config_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Vietnamese => "vi",
            Self::English => "en",
        }
    }
}

/// `appearanceMode`: 0 = theo hệ thống, 1 = sáng, 2 = tối.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const fn from_config_int(raw: i64) -> Self {
        match raw {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::System,
        }
    }

    pub const fn as_config_int(self) -> u8 {
        match self {
            Self::System => 0,
            Self::Light => 1,
            Self::Dark => 2,
        }
    }
}
