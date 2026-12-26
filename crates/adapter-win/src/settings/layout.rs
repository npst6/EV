// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Đổi nội dung trang thành vị trí từng hình, tính bằng điểm (1 điểm = 1 pixel ở 100%).

use super::model::{Action, Choice, Field, Item, Page, Toggle};
use super::pages::{self, Block, Control, Line, View};
use super::text::{text, Lang};

pub const WINDOW_W: f32 = 584.0;
pub const WINDOW_H: f32 = 468.0;
const HEADER_H: f32 = 86.0;
const NAV_Y: f32 = 46.0;
const NAV_H: f32 = 30.0;
pub const CONTENT_X: f32 = 16.0;
/// Thanh cuộn nằm trong lề phải nên thẻ rộng như nhau dù trang có cuộn hay không.
pub const CONTENT_W: f32 = WINDOW_W - 32.0;
const TOP: f32 = HEADER_H + 10.0;
const GAP: f32 = 10.0;
const HEADING_H: f32 = 17.0;
const HEADING_GAP: f32 = 5.0;
pub const PAD: f32 = 14.0;
const ROW_TALL: f32 = 44.0;
const ROW: f32 = 36.0;
const BUTTON_H: f32 = 24.0;
const FIELD_H: f32 = 26.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn inset(self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            (self.w - 2.0 * by).max(0.0),
            (self.h - 2.0 * by).max(0.0),
        )
    }

    /// Hình cao `h` nằm giữa theo chiều dọc.
    fn middle(self, x: f32, w: f32, h: f32) -> Self {
        Self::new(x, self.y + (self.h - h) / 2.0, w, h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Title,
    Brand,
    Heading,
    Body,
    Strong,
    Small,
    /// Phông biểu tượng, kèm cỡ.
    Icon(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Main,
    Muted,
    OnAccent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Sidebar,
    NavSelected,
    Card,
    Divider,
    /// Nền hàng: chỉ hiện khi rê chuột hoặc đang chọn.
    RowBack {
        first: bool,
        last: bool,
        selected: bool,
    },
    Text {
        text: String,
        font: Font,
        tone: Tone,
        align: Align,
    },
    Tile {
        page: Page,
        glyph: u8,
    },
    AppIcon,
    /// Chấm xanh cạnh chữ "Đang hoạt động".
    Dot,
    /// Biểu tượng thật của app thứ mấy trong danh sách.
    ExeIcon(usize),
    Switch(Toggle),
    Track,
    Segment {
        selected: bool,
    },
    Dropdown,
    Button {
        primary: bool,
        enabled: bool,
    },
    Field,
    /// Dấu xóa ở cuối hàng: chỉ hiện khi rê chuột lên hàng hoặc đang chọn.
    Remove {
        row: Rect,
    },
}

/// Một hình cần vẽ; `id` khác 0 thì thuộc điều khiển đó (rê chuột, nhấn, vòng chọn).
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub rect: Rect,
    pub id: u16,
    pub kind: Kind,
}

/// Điều khiển thật của Windows đặt đúng chỗ hình vẽ, để dùng bằng bàn phím và trình đọc màn hình.
#[derive(Debug, Clone, PartialEq)]
pub struct Widget {
    pub id: u16,
    pub rect: Rect,
    /// Điều trình đọc màn hình đọc: tên kèm trạng thái.
    pub name: String,
    pub field: Option<Field>,
    pub enabled: bool,
    /// Mũi tên chỉ đi trong nhóm, Tab nhảy sang nhóm kế.
    pub starts_group: bool,
    pub tab_stop: bool,
    /// Thuộc cột trái, không cuộn theo trang.
    pub fixed: bool,
}

/// Đo bề rộng chữ: trên Windows là phông thật, ca kiểm dùng ước lượng.
pub trait Measure {
    fn width(&self, text: &str, font: Font) -> f32;
}

#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub side: Vec<Element>,
    pub body: Vec<Element>,
    pub widgets: Vec<Widget>,
    pub rows: Vec<Rect>,
    pub cards: Vec<Rect>,
    pub height: f32,
}

struct Builder<'a> {
    out: Layout,
    view: &'a View,
    lang: Lang,
    measure: &'a dyn Measure,
    y: f32,
}

pub fn build(page: Page, view: &View, lang: Lang, _window_h: f32, measure: &dyn Measure) -> Layout {
    let mut b = Builder {
        out: Layout::default(),
        view,
        lang,
        measure,
        y: TOP,
    };
    b.top_tabs(page);
    for block in pages::build(page, view, lang) {
        b.block(block);
    }
    // Khoảng cách sau thẻ cuối đóng vai lề dưới.
    b.out.height = b.y + 4.0;
    b.out
}

impl Builder<'_> {
    fn push(&mut self, rect: Rect, id: u16, kind: Kind) {
        self.out.body.push(Element { rect, id, kind });
    }

    fn text(&mut self, rect: Rect, text: &str, font: Font, tone: Tone, align: Align) {
        self.push(
            rect,
            0,
            Kind::Text {
                text: text.to_owned(),
                font,
                tone,
                align,
            },
        );
    }

    fn widget(&mut self, id: u16, rect: Rect, name: String) -> &mut Widget {
        let at = self.out.widgets.len();
        self.out.widgets.push(Widget {
            id,
            rect,
            name,
            field: None,
            enabled: true,
            starts_group: true,
            tab_stop: true,
            fixed: false,
        });
        &mut self.out.widgets[at]
    }

    fn top_tabs(&mut self, page: Page) {
        let mut top = Vec::new();
        let mut add = |rect, id, kind| top.push(Element { rect, id, kind });
        // Nền thanh đầu cố định che phần nội dung cuộn phía trên.
        let panel = Rect::new(0.0, 0.0, WINDOW_W, HEADER_H);
        add(panel, 0, Kind::Sidebar);
        // Hàng 1: Logo + tên EnVi + phiên bản bên trái; chấm xanh + trạng thái hoạt động bên phải.
        add(Rect::new(CONTENT_X, 10.0, 26.0, 26.0), 0, Kind::AppIcon);
        add(
            Rect::new(CONTENT_X + 34.0, 12.0, 180.0, 22.0),
            0,
            Kind::Text {
                text: format!("EnVi v{}", env!("CARGO_PKG_VERSION")),
                font: Font::Brand,
                tone: Tone::Main,
                align: Align::Left,
            },
        );
        let active_txt = text("Đang hoạt động", "Active").get(self.lang);
        let status_w = self.measure.width(active_txt, Font::Small) + 8.0;
        let status_x = WINDOW_W - CONTENT_X - status_w;
        add(Rect::new(status_x - 12.0, 20.0, 7.0, 7.0), 0, Kind::Dot);
        add(
            Rect::new(status_x, 15.0, status_w, 16.0),
            0,
            Kind::Text {
                text: active_txt.to_owned(),
                font: Font::Small,
                tone: Tone::Muted,
                align: Align::Left,
            },
        );
        // Hàng 2: Thanh 5 Tab ngang dạng viên thuốc bo tròn (`Gõ · Gõ tắt · Ứng dụng · Hệ thống · Thông tin`).
        let track = Rect::new(CONTENT_X, NAV_Y, CONTENT_W, NAV_H);
        add(track, 0, Kind::Track);
        let count = Page::ALL.len() as f32;
        let inner = track.inset(2.0);
        let tab_w = inner.w / count;
        for (i, item) in Page::ALL.into_iter().enumerate() {
            let rect = Rect::new(inner.x + i as f32 * tab_w, inner.y, tab_w, inner.h);
            let selected = item == page;
            add(
                rect,
                item.id(),
                if selected {
                    Kind::NavSelected
                } else {
                    Kind::RowBack {
                        first: true,
                        last: true,
                        selected: false,
                    }
                },
            );
            let tone = if selected { Tone::OnAccent } else { Tone::Main };
            let nav_font = if selected { Font::Strong } else { Font::Body };
            let title = item.title().get(self.lang);
            add(
                rect,
                0,
                Kind::Text {
                    text: title.to_owned(),
                    font: nav_font,
                    tone,
                    align: Align::Center,
                },
            );
            let name = self.chosen(title, selected);
            let widget = self.widget(item.id(), rect, name);
            widget.starts_group = i == 0;
            widget.tab_stop = selected;
            widget.fixed = true;
        }
        self.out.side = top;
    }

    /// Windows không cho nút tự vẽ báo trạng thái, nên trạng thái nằm ngay trong tên.
    fn chosen(&self, name: &str, selected: bool) -> String {
        if selected {
            format!("{name}, {}", text("đang chọn", "selected").get(self.lang))
        } else {
            name.to_owned()
        }
    }

    fn block(&mut self, block: Block) {
        match block {
            Block::Hero { title, sub, toggle } => self.hero(title, sub, toggle),
            Block::Note(note) => {
                let rect = Rect::new(CONTENT_X, self.y, CONTENT_W, HEADING_H);
                self.text(rect, note, Font::Body, Tone::Muted, Align::Left);
                self.y = rect.bottom() + 12.0;
            }
            Block::Group {
                title,
                actions,
                lines,
            } => self.group(title, actions, &lines),
            Block::About { version, privacy } => {
                let center = CONTENT_X + CONTENT_W / 2.0;
                self.push(
                    Rect::new(center - 48.0, self.y, 96.0, 96.0),
                    0,
                    Kind::AppIcon,
                );
                self.y += 96.0 + 12.0;
                for (line, h, font, tone) in [
                    ("EnVi", 30.0, Font::Title, Tone::Main),
                    (version.as_str(), 20.0, Font::Body, Tone::Muted),
                    (privacy, 20.0, Font::Body, Tone::Muted),
                ] {
                    let rect = Rect::new(CONTENT_X, self.y, CONTENT_W, h);
                    self.text(rect, line, font, tone, Align::Center);
                    self.y += h + 2.0;
                }
                self.y += GAP;
            }
        }
    }

    fn card(&mut self, h: f32) -> Rect {
        let rect = Rect::new(CONTENT_X, self.y, CONTENT_W, h);
        self.push(rect, 0, Kind::Card);
        self.out.cards.push(rect);
        self.y += h + GAP;
        rect
    }

    fn hero(&mut self, title: &str, sub: &str, toggle: Toggle) {
        let card = self.card(68.0);
        self.out.rows.push(card);
        self.push(
            card,
            toggle.id(),
            Kind::RowBack {
                first: true,
                last: true,
                selected: false,
            },
        );
        self.push(
            card.middle(card.x + PAD, 40.0, 40.0),
            0,
            Kind::Tile {
                page: Page::Typing,
                glyph: 22,
            },
        );
        let switch = card.middle(card.right() - PAD - 52.0, 52.0, 30.0);
        let x = card.x + PAD + 40.0 + 12.0;
        let w = switch.x - PAD - x;
        self.text(
            Rect::new(x, card.y + 14.0, w, 21.0),
            title,
            Font::Brand,
            Tone::Main,
            Align::Left,
        );
        self.text(
            Rect::new(x, card.y + 36.0, w, 17.0),
            sub,
            Font::Small,
            Tone::Muted,
            Align::Left,
        );
        self.switch(card, switch, title, toggle);
    }

    fn switch(&mut self, row: Rect, rect: Rect, title: &str, toggle: Toggle) {
        self.push(rect, toggle.id(), Kind::Switch(toggle));
        let state = if toggle.get(&self.view.cfg) {
            text("bật", "on")
        } else {
            text("tắt", "off")
        };
        let name = format!("{title}: {}", state.get(self.lang));
        // Cả hàng bấm được, như các hàng công tắc của Windows.
        self.widget(toggle.id(), row, name);
    }

    fn group(&mut self, title: Option<&str>, actions: &[Action], lines: &[Line]) {
        if let Some(title) = title {
            let rect = Rect::new(CONTENT_X, self.y, CONTENT_W, HEADING_H);
            let taken = self.buttons(rect, rect.right(), actions, title);
            self.text(
                Rect {
                    w: rect.w - taken,
                    ..rect
                },
                title,
                Font::Heading,
                Tone::Main,
                Align::Left,
            );
            self.y = rect.bottom() + HEADING_GAP;
        }
        let height = |line: &Line| match line {
            Line::Setting { sub: Some(_), .. } => ROW_TALL,
            Line::Fields(..) | Line::Picker(..) => 46.0,
            _ => ROW,
        };
        let card = self.card(lines.iter().map(height).sum());
        let mut y = card.y;
        for (i, line) in lines.iter().enumerate() {
            let row = Rect::new(card.x, y, card.w, height(line));
            self.out.rows.push(row);
            self.line(row, line, i == 0, i + 1 == lines.len());
            if i > 0 {
                let line = Rect::new(row.x + PAD, row.y, row.w - 2.0 * PAD, 1.0);
                self.push(line, 0, Kind::Divider);
            }
            y = row.bottom();
        }
    }

    fn line(&mut self, row: Rect, line: &Line, first: bool, last: bool) {
        let id = match line {
            Line::Setting {
                control: Control::Switch(toggle),
                ..
            } => toggle.id(),
            Line::Macro { item, .. } => item.id(),
            _ => 0,
        };
        let selected = matches!(line, Line::Macro { selected: true, .. });
        self.push(
            row,
            id,
            Kind::RowBack {
                first,
                last,
                selected,
            },
        );
        let x = row.x + PAD;
        let end = row.right() - PAD;
        match line {
            Line::Setting {
                title,
                sub,
                control,
            } => {
                let left = self.control(row, title, control);
                let w = left - PAD - x;
                if let Some(sub) = sub {
                    self.text(
                        Rect::new(x, row.y + 9.0, w, 18.0),
                        title,
                        Font::Body,
                        Tone::Main,
                        Align::Left,
                    );
                    self.text(
                        Rect::new(x, row.y + 27.0, w, 16.0),
                        sub,
                        Font::Small,
                        Tone::Muted,
                        Align::Left,
                    );
                } else {
                    let rect = Rect::new(x, row.y, w, row.h);
                    self.text(rect, title, Font::Body, Tone::Main, Align::Left);
                }
            }
            Line::Macro {
                item,
                key,
                value,
                selected,
            } => {
                let (main, muted) = if *selected {
                    (Tone::OnAccent, Tone::OnAccent)
                } else {
                    (Tone::Main, Tone::Muted)
                };
                let key_rect = Rect::new(x, row.y, 120.0, row.h);
                self.text(key_rect, key, Font::Strong, main, Align::Left);
                let value_rect = Rect::new(x + 132.0, row.y, end - x - 132.0, row.h);
                self.text(value_rect, value, Font::Body, muted, Align::Left);
                let name = self.chosen(&format!("{key}: {value}"), *selected);
                let tab_stop = *selected || (first && self.view.selected_macro.is_none());
                let widget = self.widget(item.id(), row, name);
                widget.starts_group = first;
                widget.tab_stop = tab_stop;
            }
            Line::App { index, name } => {
                self.push(row.middle(x, 24.0, 24.0), 0, Kind::ExeIcon(*index));
                let rect = Rect::new(x + 34.0, row.y, end - 34.0 - x - 34.0, row.h);
                self.text(rect, name, Font::Body, Tone::Main, Align::Left);
                self.remove(row, Item::RemoveApp(*index), name);
            }
            Line::Host { index, name } => {
                let rect = Rect::new(x, row.y, end - 34.0 - x, row.h);
                self.text(rect, name, Font::Body, Tone::Main, Align::Left);
                self.remove(row, Item::RemoveHost(*index), name);
            }
            Line::Hint(hint) => {
                let rect = Rect::new(x, row.y, end - x, row.h);
                self.text(rect, hint, Font::Body, Tone::Muted, Align::Left);
            }
            Line::Fields(fields, action) => {
                let space = end - x - self.button_width(*action) - 8.0;
                let mut at = x;
                for (i, field) in fields.iter().enumerate() {
                    let last = i + 1 == fields.len();
                    let w = if last { x + space - at } else { 124.0 };
                    let rect = row.middle(at, w, FIELD_H);
                    self.push(rect, field.id(), Kind::Field);
                    // Ô chữ của Windows luôn dán chữ lên mép trên, nên thu nhỏ rồi đặt giữa khung.
                    let inner = rect.middle(rect.x + 8.0, rect.w - 16.0, 18.0);
                    let name = field.hint().get(self.lang).to_owned();
                    self.widget(field.id(), inner, name).field = Some(*field);
                    at = rect.right() + 8.0;
                }
                self.buttons(row, end, &[*action], "");
            }
            Line::Picker(choice, action) => {
                let w = end - x - self.button_width(*action) - 8.0;
                self.dropdown(row.middle(x, w, FIELD_H), "", *choice);
                self.buttons(row, end, &[*action], "");
            }
        }
    }

    fn remove(&mut self, row: Rect, item: Item, name: &str) {
        let rect = row.middle(row.right() - PAD - 24.0, 24.0, 24.0);
        self.push(rect, item.id(), Kind::Remove { row });
        let label = Action::DeleteMacro.label().get(self.lang);
        self.widget(item.id(), rect, format!("{label} {name}"));
    }

    /// Trả về mép trái của điều khiển để phần chữ biết phải dừng ở đâu.
    fn control(&mut self, row: Rect, title: &str, control: &Control) -> f32 {
        let end = row.right() - PAD;
        match control {
            Control::Switch(toggle) => {
                let rect = row.middle(end - 38.0, 38.0, 22.0);
                self.switch(row, rect, title, *toggle);
                rect.x
            }
            Control::Segment(choice) => self.segments(row, end, title, *choice),
            Control::Dropdown(choice) => {
                let widest = choice
                    .options()
                    .iter()
                    .map(|o| self.measure.width(o.get(self.lang), Font::Body))
                    .fold(60.0, f32::max);
                let w = (widest + 10.0 + 28.0).ceil();
                let rect = row.middle(end - w, w, BUTTON_H);
                self.dropdown(rect, title, *choice);
                rect.x
            }
            Control::Buttons(actions) => end - self.buttons(row, end, actions, title),
            Control::Value(value) => {
                let w = self.measure.width(value, Font::Body).ceil() + 2.0;
                let rect = Rect::new(end - w, row.y, w, row.h);
                self.text(rect, value, Font::Body, Tone::Muted, Align::Left);
                rect.x
            }
        }
    }

    fn segments(&mut self, row: Rect, end: f32, title: &str, choice: Choice) -> f32 {
        let options = choice.options();
        let widest = options
            .iter()
            .map(|o| self.measure.width(o.get(self.lang), Font::Body))
            .fold(30.0, f32::max);
        let w = (widest + 24.0).ceil();
        let track = row.middle(
            end - w * options.len() as f32,
            w * options.len() as f32,
            BUTTON_H,
        );
        self.push(track, 0, Kind::Track);
        let current = choice.get(&self.view.cfg);
        for (i, option) in options.iter().enumerate() {
            let id = choice.id() + i as u16;
            let rect = Rect::new(track.x + i as f32 * w, track.y, w, track.h);
            let selected = i == current;
            self.push(rect, id, Kind::Segment { selected });
            let label = option.get(self.lang);
            let font = if selected { Font::Strong } else { Font::Body };
            self.text(rect, label, font, Tone::Main, Align::Center);
            let name = self.chosen(&format!("{title}: {label}"), selected);
            let widget = self.widget(id, rect, name);
            widget.starts_group = i == 0;
            widget.tab_stop = selected;
        }
        track.x
    }

    fn dropdown(&mut self, rect: Rect, title: &str, choice: Choice) {
        let (value, enabled) = if choice == Choice::RunningApp {
            match self.view.running.get(self.view.picked) {
                Some(name) => (name.clone(), true),
                None => {
                    let none = text("Không có ứng dụng nào đang mở", "No open apps to add");
                    (none.get(self.lang).to_owned(), false)
                }
            }
        } else {
            let option = choice.options().get(choice.get(&self.view.cfg));
            let value = option.map(|o| o.get(self.lang)).unwrap_or_default();
            (value.to_owned(), true)
        };
        self.push(rect, choice.id(), Kind::Dropdown);
        self.text(
            Rect::new(rect.x + 10.0, rect.y, rect.w - 10.0 - 24.0, rect.h),
            &value,
            Font::Body,
            if enabled { Tone::Main } else { Tone::Muted },
            Align::Left,
        );
        let name = if title.is_empty() {
            value
        } else {
            format!("{title}: {value}")
        };
        self.widget(choice.id(), rect, name).enabled = enabled;
    }

    fn button_width(&self, action: Action) -> f32 {
        let label = action.label().get(self.lang);
        (self.measure.width(label, Font::Body) + 24.0).ceil()
    }

    fn action_enabled(&self, action: Action) -> bool {
        match action {
            Action::DeleteMacro => self.view.selected_macro.is_some(),
            Action::ExportMacros => !self.view.cfg.macros.is_empty(),
            Action::AddApp => !self.view.running.is_empty(),
            _ => true,
        }
    }

    /// Xếp nút sát mép phải `end`; trả về bề rộng đã dùng.
    fn buttons(&mut self, row: Rect, end: f32, actions: &[Action], title: &str) -> f32 {
        let widths: Vec<f32> = actions.iter().map(|a| self.button_width(*a)).collect();
        let gaps = 6.0 * actions.len().saturating_sub(1) as f32;
        let total = widths.iter().sum::<f32>() + gaps;
        let mut x = end - total;
        for (action, w) in actions.iter().zip(widths) {
            let rect = row.middle(x, w, BUTTON_H);
            let enabled = self.action_enabled(*action);
            let primary = action.is_primary();
            self.push(rect, action.id(), Kind::Button { primary, enabled });
            let label = action.label().get(self.lang);
            let tone = match (enabled, primary) {
                (false, _) => Tone::Muted,
                (true, true) => Tone::OnAccent,
                (true, false) => Tone::Main,
            };
            self.text(rect, label, Font::Body, tone, Align::Center);
            let name = if title.is_empty() {
                label.to_owned()
            } else {
                format!("{label}, {title}")
            };
            self.widget(action.id(), rect, name).enabled = enabled;
            x += w + 6.0;
        }
        total
    }
}
