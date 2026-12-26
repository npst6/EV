// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Vẽ bố cục lên bộ đệm. Không giữ trạng thái: cùng dữ liệu vào thì cùng ảnh ra.

use super::canvas::{solid, Canvas, Logo};
use super::ffi::Handle;
use crate::settings::layout::{
    Align, Element, Font, Kind, Layout, Rect, Tone, CONTENT_X, PAD, WINDOW_W,
};
use crate::settings::model::Toggle;
use crate::settings::palette::{palette, tile, tile_top, Palette, Rgb, Shade};

const DELETE_GLYPH: char = '\u{E711}';
const CHEVRON_GLYPH: char = '\u{E70D}';

/// Những gì thay đổi theo chuột, bàn phím và thời gian.
#[derive(Debug)]
pub struct Look<'a> {
    pub dark: bool,
    /// Chế độ tương phản cao của Windows.
    pub contrast: bool,
    /// Con trỏ chuột, theo toạ độ cửa sổ.
    pub mouse: Option<(f32, f32)>,
    pub pressed: u16,
    /// Điều khiển cần vòng chọn; 0 là không.
    pub focus: u16,
    pub scroll: f32,
    /// 1 là trang đã hiện hẳn.
    pub shown: f32,
    pub toast: Option<&'a str>,
    /// Núm gạt đang trượt: 0 tắt, 1 bật.
    pub knobs: &'a [(Toggle, f32)],
    pub logo: &'a Logo,
    pub icons: &'a [Handle],
    pub cfg: &'a envi_runtime::EnViRuntimeConfig,
}

struct Painter<'a> {
    canvas: &'a Canvas<'a>,
    look: &'a Look<'a>,
    colors: Palette,
    mouse: Option<(f32, f32)>,
}

/// Thanh cuộn: vị trí núm kéo, hoặc `None` nếu trang vừa cửa sổ.
pub fn scroll_thumb(height: f32, view_h: f32, scroll: f32) -> Option<Rect> {
    let most = height - view_h;
    if most <= 0.5 {
        return None;
    }
    let track = view_h - 16.0;
    let h = (track * view_h / height).max(32.0);
    let y = 8.0 + (track - h) * (scroll / most).clamp(0.0, 1.0);
    Some(Rect::new(WINDOW_W - 10.0, y, 5.0, h))
}

pub fn draw(canvas: &mut Canvas<'_>, layout: &Layout, look: &Look<'_>, view_h: f32) {
    let colors = palette(look.dark);
    let scrolled = canvas.scrolled;
    let page = Painter {
        canvas,
        look,
        colors,
        mouse: look.mouse.map(|(x, y)| (x, y + look.scroll)),
    };
    let whole = Rect::new(0.0, look.scroll - 2.0, WINDOW_W, view_h + 4.0);
    canvas.round(whole, 0.0, solid(colors.window));
    for element in &layout.body {
        if element.rect.bottom() >= whole.y && element.rect.y <= whole.bottom() {
            page.element(element);
        }
    }
    if look.shown < 1.0 {
        let veil = Shade {
            color: colors.window,
            alpha: 1.0 - look.shown,
        };
        let area = Rect::new(CONTENT_X - 8.0, whole.y, WINDOW_W, whole.h);
        canvas.round(area, 0.0, veil);
    }

    canvas.scrolled = 0;
    let still = Painter {
        canvas,
        look,
        colors,
        mouse: look.mouse,
    };
    for element in &layout.side {
        still.element(element);
    }
    if let Some(thumb) = scroll_thumb(layout.height, view_h, look.scroll) {
        // Phủ dải mờ rất nhẹ ở mép dưới khi còn nội dung cuộn xuống để người dùng nhận ra ngay.
        if look.scroll + view_h < layout.height - 2.0 {
            let fade_x = 200.0;
            let fade_w = WINDOW_W - fade_x - 10.0;
            for (i, alpha) in [(0, 0.25_f32), (1, 0.55), (2, 0.85)] {
                let y = view_h - 12.0 + (i as f32) * 4.0;
                canvas.round(
                    Rect::new(fade_x, y, fade_w, 4.0),
                    0.0,
                    Shade {
                        color: colors.window,
                        alpha,
                    },
                );
            }
        }
        let near = look.mouse.is_some_and(|(x, _)| x >= WINDOW_W - 14.0);
        let alpha = if near { 0.55 } else { 0.30 };
        canvas.round(
            thumb,
            2.5,
            Shade {
                color: colors.text.color,
                alpha,
            },
        );
    }
    if let Some(text) = look.toast {
        still.toast(text, view_h);
    }
    canvas.finish();
    canvas.scrolled = scrolled;
}

impl Painter<'_> {
    fn over(&self, rect: Rect) -> bool {
        self.mouse.is_some_and(|(x, y)| rect.contains(x, y))
    }

    fn tone(&self, tone: Tone) -> Rgb {
        match tone {
            Tone::Main => self.colors.text.over(self.colors.card),
            Tone::Muted if self.look.contrast => self.colors.text.over(self.colors.card),
            Tone::Muted => self.colors.muted.over(self.colors.card),
            Tone::OnAccent => Rgb::WHITE,
        }
    }

    /// Vòng chọn cách điều khiển một khe nhỏ để thấy được cả trên nền màu nhấn.
    fn focus_ring(&self, id: u16, rect: Rect, radius: f32) {
        if id != 0 && id == self.look.focus {
            let ring = rect.inset(-2.5);
            self.canvas
                .outline(ring, radius + 2.5, 2.0, solid(self.colors.accent));
        }
    }

    /// Nút: rê chuột đậm thêm một chút, nhấn thì đậm hơn nữa.
    fn button_fill(&self, id: u16, rect: Rect) -> Shade {
        let strength = if id != 0 && self.look.pressed == id {
            2.0
        } else if self.over(rect) {
            1.5
        } else {
            1.0
        };
        Shade {
            alpha: self.colors.button.alpha * strength,
            ..self.colors.button
        }
    }

    fn accent_fill(&self, id: u16, rect: Rect) -> Rgb {
        let accent = self.colors.accent;
        if id != 0 && self.look.pressed == id {
            accent.mix(Rgb::BLACK, 0.18)
        } else if self.over(rect) {
            accent.mix(Rgb::BLACK, 0.07)
        } else {
            accent
        }
    }

    fn element(&self, element: &Element) {
        let (canvas, colors, rect) = (self.canvas, &self.colors, element.rect);
        let id = element.id;
        match &element.kind {
            Kind::Sidebar => {
                // Bóng đổ mềm tạo chiều sâu tách biệt thanh bên với vùng nội dung (Apple HIG / Win11 Fluent).
                let sh_alpha = if self.look.dark { 0.24 } else { 0.05 };
                canvas.round(
                    Rect {
                        x: rect.x + 1.0,
                        y: rect.y + 1.5,
                        ..rect
                    },
                    16.0,
                    Shade {
                        color: Rgb::BLACK,
                        alpha: sh_alpha,
                    },
                );
                canvas.round(rect, 16.0, solid(colors.sidebar));
                self.hairline(rect, 16.0);
                self.edge(rect, 16.0);
            }
            Kind::NavSelected => {
                // Kết hợp tinh hoa Win11 Fluent (vạch nhấn dọc tinh tế) + macOS (viên chọn bo 8px nổi khối).
                canvas.round(
                    Rect {
                        y: rect.y + 1.0,
                        ..rect
                    },
                    8.0,
                    Shade {
                        color: Rgb::BLACK,
                        alpha: if self.look.dark { 0.26 } else { 0.12 },
                    },
                );
                canvas.round(rect, 8.0, solid(colors.accent));
                let pill_h = 14.0_f32.min(rect.h - 10.0).max(8.0);
                let pill = Rect::new(rect.x + 3.0, rect.y + (rect.h - pill_h) * 0.5, 3.0, pill_h);
                canvas.round(
                    pill,
                    1.5,
                    Shade {
                        color: Rgb::WHITE,
                        alpha: 0.90,
                    },
                );
                self.focus_ring(id, rect, 8.0);
            }
            Kind::Card => {
                // Bóng đổ mềm 2 tầng chuẩn Apple HIG & Windows 11 giúp thẻ nổi khối sắc nét trên nền cửa sổ.
                let (a1, a2) = if self.look.dark {
                    (0.24, 0.12)
                } else {
                    (0.05, 0.025)
                };
                canvas.round(
                    Rect {
                        y: rect.y + 3.0,
                        ..rect
                    },
                    12.0,
                    Shade {
                        color: Rgb::BLACK,
                        alpha: a2,
                    },
                );
                canvas.round(
                    Rect {
                        y: rect.y + 1.2,
                        ..rect
                    },
                    12.0,
                    Shade {
                        color: Rgb::BLACK,
                        alpha: a1,
                    },
                );
                canvas.round(rect, 12.0, solid(colors.card));
                self.hairline(rect, 12.0);
                self.edge(rect, 12.0);
            }
            Kind::Divider => {
                let pixel = 1.0 / canvas.scale;
                canvas.round(Rect { h: pixel, ..rect }, 0.0, colors.line);
            }
            Kind::RowBack {
                first,
                last,
                selected,
            } => {
                // Cột trái cao 32 nên bo 8, hàng trong thẻ bo theo góc thẻ.
                let corner = if rect.h < 40.0 { 8.0 } else { 12.0 };
                let (top, bottom) = (
                    if *first { corner } else { 0.0 },
                    if *last { corner } else { 0.0 },
                );
                if *selected {
                    canvas.round_ends(rect, top, bottom, solid(colors.accent));
                } else if self.over(rect) {
                    canvas.round_ends(rect, top, bottom, colors.hover);
                }
                // Hàng công tắc có vòng chọn ở chính công tắc.
                if Toggle::from_id(id).is_none() && id == self.look.focus && id != 0 {
                    canvas.outline(rect.inset(2.0), corner - 2.0, 2.0, solid(colors.accent));
                }
            }
            Kind::Text {
                text,
                font,
                tone,
                align,
            } => canvas.text(rect, text, *font, self.tone(*tone), *align),
            Kind::Tile { page, glyph } => {
                let color = tile(*page, self.look.dark);
                let radius = if rect.w > 30.0 { 10.0 } else { 6.0 };
                canvas.gradient(rect, radius, tile_top(color), color);
                let px = 1.0 / canvas.scale;
                canvas.outline(
                    rect.inset(px * 0.5),
                    radius - px * 0.5,
                    px,
                    Shade {
                        color: Rgb::WHITE,
                        alpha: 0.30,
                    },
                );
                canvas.glyph(rect, page.glyph(), *glyph, Rgb::WHITE);
            }
            Kind::AppIcon => canvas.logo(rect, self.look.logo),
            Kind::Dot => {
                let green = if self.look.dark { 0x30_D158 } else { 0x34_C759 };
                canvas.round(rect, rect.h / 2.0, solid(Rgb(green)));
            }
            Kind::ExeIcon(index) => {
                if let Some(icon) = self.look.icons.get(*index).filter(|i| !i.is_null()) {
                    canvas.icon(rect, *icon);
                }
            }
            Kind::Switch(toggle) => self.switch(id, rect, *toggle),
            Kind::Track => {
                canvas.round(rect, 8.0, colors.button);
                self.hairline(rect, 8.0);
            }
            Kind::Segment { selected } => {
                if *selected {
                    let thumb = rect.inset(2.0);
                    let shadow = Shade {
                        color: Rgb::BLACK,
                        alpha: if self.look.dark { 0.24 } else { 0.12 },
                    };
                    canvas.round(
                        Rect {
                            y: thumb.y + 0.8,
                            ..thumb
                        },
                        6.0,
                        shadow,
                    );
                    let fill = if self.look.dark {
                        Rgb(0x52_5256)
                    } else {
                        Rgb::WHITE
                    };
                    canvas.round(thumb, 6.0, solid(fill));
                    self.hairline(thumb, 6.0);
                } else if self.over(rect) {
                    canvas.round(rect.inset(2.0), 6.0, colors.hover);
                }
                self.focus_ring(id, rect, 8.0);
            }
            Kind::Dropdown => {
                canvas.round(rect, 7.0, self.button_fill(id, rect));
                self.hairline(rect, 7.0);
                self.edge(rect, 7.0);
                let arrow = Rect::new(rect.right() - 24.0, rect.y, 18.0, rect.h);
                canvas.glyph(arrow, CHEVRON_GLYPH, 9, self.tone(Tone::Muted));
                self.focus_ring(id, rect, 7.0);
            }
            Kind::Button { primary, enabled } => {
                let fill = match (enabled, primary) {
                    (false, _) => colors.button,
                    (true, true) => solid(self.accent_fill(id, rect)),
                    (true, false) => self.button_fill(id, rect),
                };
                canvas.round(rect, 7.0, fill);
                if !primary {
                    self.hairline(rect, 7.0);
                }
                self.edge(rect, 7.0);
                self.focus_ring(id, rect, 7.0);
            }
            Kind::Field => {
                canvas.round(rect, 7.0, solid(colors.window));
                canvas.outline(rect, 7.0, 1.0, colors.line);
                self.focus_ring(id, rect, 7.0);
            }
            Kind::Remove { row } => {
                let focused = id == self.look.focus;
                if focused || self.over(*row) {
                    if self.over(rect) || focused {
                        canvas.round(rect, 7.0, self.button_fill(id, rect));
                    }
                    canvas.glyph(rect, DELETE_GLYPH, 11, self.tone(Tone::Muted));
                }
                self.focus_ring(id, rect, 7.0);
            }
        }
    }

    /// Viền mảnh 1 pixel vật lý giúp thẻ, cột trái và nút sắc nét trên nền sáng lẫn tối.
    fn hairline(&self, rect: Rect, radius: f32) {
        if self.look.contrast {
            return;
        }
        let px = 1.0 / self.canvas.scale;
        let rim = if self.look.dark {
            Shade {
                color: Rgb::WHITE,
                alpha: 0.08,
            }
        } else {
            Shade {
                color: Rgb::BLACK,
                alpha: 0.06,
            }
        };
        self.canvas
            .outline(rect.inset(px * 0.5), (radius - px * 0.5).max(0.0), px, rim);
    }

    /// Tương phản cao: mọi khối có viền rõ, vì nền thẻ gần trùng nền cửa sổ.
    fn edge(&self, rect: Rect, radius: f32) {
        if self.look.contrast {
            self.canvas
                .outline(rect, radius, 1.0, solid(self.tone(Tone::Main)));
        }
    }

    fn switch(&self, id: u16, rect: Rect, toggle: Toggle) {
        let on = self
            .look
            .knobs
            .iter()
            .find(|(t, _)| *t == toggle)
            .map_or_else(
                || f32::from(u8::from(toggle.get(self.look.cfg))),
                |(_, at)| *at,
            );
        let radius = rect.h / 2.0;
        let off = self.colors.switch_off.over(self.colors.card);
        let track = off.mix(self.colors.accent, on);
        self.canvas.round(rect, radius, solid(track));
        self.edge(rect, radius);
        let size = rect.h - 4.0;
        let x = rect.x + 2.0 + (rect.w - 4.0 - size) * on;
        let knob = Rect::new(x, rect.y + 2.0, size, size);
        let shadow = Shade {
            color: Rgb::BLACK,
            alpha: 0.22,
        };
        self.canvas.round(
            Rect {
                y: knob.y + 0.8,
                ..knob
            },
            size / 2.0,
            shadow,
        );
        self.canvas.round(knob, size / 2.0, solid(Rgb::WHITE));
        self.focus_ring(id, rect, radius);
    }

    fn toast(&self, text: &str, view_h: f32) {
        use crate::settings::layout::{Measure, CONTENT_W};
        let w = (self.canvas.fonts.width(text, Font::Body) + 2.0 * PAD + 4.0).min(CONTENT_W);
        let x = CONTENT_X + (CONTENT_W - w) / 2.0;
        let rect = Rect::new(x, view_h - 50.0, w, 34.0);
        // Nền ngược với cửa sổ để không lẫn vào thẻ bên dưới.
        let back = self.colors.text.color.mix(self.colors.window, 0.16);
        self.canvas.round(rect, 17.0, solid(back));
        self.canvas.text(
            rect.inset(2.0),
            text,
            Font::Body,
            self.colors.window,
            Align::Center,
        );
    }
}
