// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Bảng màu trong `docs/guides/GIAO-DIEN.md`. Đổi ở tài liệu trước rồi mới đổi ở đây.

use super::model::Page;

/// `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u32);

impl Rgb {
    pub const WHITE: Self = Self(0xFF_FFFF);
    pub const BLACK: Self = Self(0);

    pub const fn channels(self) -> [u32; 3] {
        [(self.0 >> 16) & 0xFF, (self.0 >> 8) & 0xFF, self.0 & 0xFF]
    }

    /// Trộn `top` lên màu này; `amount` từ 0 tới 1.
    pub fn mix(self, top: Self, amount: f32) -> Self {
        let (a, b) = (self.channels(), top.channels());
        let amount = amount.clamp(0.0, 1.0);
        let one = |i: usize| {
            let (from, to) = (a[i] as f32, b[i] as f32);
            (from + (to - from) * amount).round() as u32
        };
        Self(one(0) << 16 | one(1) << 8 | one(2))
    }
}

/// Màu phủ có độ trong; giữ nguyên dạng trong tài liệu để dễ đối chiếu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shade {
    pub color: Rgb,
    pub alpha: f32,
}

impl Shade {
    pub fn over(self, base: Rgb) -> Rgb {
        base.mix(self.color, self.alpha)
    }
}

const fn black(alpha: f32) -> Shade {
    Shade {
        color: Rgb::BLACK,
        alpha,
    }
}

const fn white(alpha: f32) -> Shade {
    Shade {
        color: Rgb::WHITE,
        alpha,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub window: Rgb,
    pub sidebar: Rgb,
    pub card: Rgb,
    pub line: Shade,
    pub text: Shade,
    pub muted: Shade,
    pub hover: Shade,
    pub button: Shade,
    pub switch_off: Shade,
    pub accent: Rgb,
}

pub const LIGHT: Palette = Palette {
    // Khớp chuẩn SwiftUI `.formStyle(.grouped)` trên macOS: thẻ trắng tinh nổi trên nền xám rất nhẹ.
    window: Rgb(0xF5_F5F7),
    sidebar: Rgb(0xEF_EFF2),
    card: Rgb(0xFF_FFFF),
    line: black(0.10),
    text: black(0.85),
    muted: black(0.55),
    hover: black(0.03),
    button: black(0.06),
    switch_off: black(0.12),
    accent: Rgb(0x00_88FF),
};

pub const DARK: Palette = Palette {
    window: Rgb(0x1E_1E1E),
    sidebar: Rgb(0x2A_2A2C),
    card: Rgb(0x28_2828),
    line: white(0.12),
    text: white(0.85),
    muted: white(0.60),
    hover: white(0.045),
    button: white(0.10),
    switch_off: white(0.18),
    accent: Rgb(0x00_91FF),
};

pub const fn palette(dark: bool) -> Palette {
    if dark {
        DARK
    } else {
        LIGHT
    }
}

/// Màu ô biểu tượng của từng trang.
pub const fn tile(page: Page, dark: bool) -> Rgb {
    let (light, night) = match page {
        Page::Typing => (0x00_88FF, 0x00_91FF),
        Page::Macros => (0x61_55F5, 0x6D_7CFF),
        Page::Apps => (0x34_C759, 0x30_D158),
        Page::System => (0x8E_8E93, 0x98_989D),
        Page::About => (0x00_C3D0, 0x00_D2E0),
    };
    Rgb(if dark { night } else { light })
}

/// Đỉnh ô biểu tượng pha 22% trắng, đáy giữ nguyên màu.
pub fn tile_top(color: Rgb) -> Rgb {
    color.mix(Rgb::WHITE, 0.22)
}
