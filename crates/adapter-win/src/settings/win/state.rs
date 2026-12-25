// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Trạng thái cửa sổ Cài đặt: dựng trang, xếp điều khiển con, vẽ, cuộn và chuyển động.
//!
//! Quy tắc: không gọi hàm nào của Windows có gửi thông điệp (SetFocus, SetWindowPos…) khi đang
//! mượn `STATE`, vì thông điệp quay lại đúng cửa sổ này.

use std::cell::{Cell, RefCell};
use std::ptr;
use std::rc::Rc;

use envi_runtime::EnViRuntimeConfig;

use super::apps::{self, App};
use super::canvas::{colorref, Buffer, Canvas, Fonts, Logo};
use super::children::{create, place, update, Child};
use super::ffi::*;
use super::paint::{self, Look};
use super::system;
use crate::settings::layout::{self, Font, Kind, Layout, Rect, WINDOW_H, WINDOW_W};
use crate::settings::model::{Field, Page, Toggle};
use crate::settings::pages::View;
use crate::settings::palette::palette;
use crate::settings::text;

pub const FRAME_TIMER: usize = 1;
pub const HOVER_TIMER: usize = 2;
pub const TOAST_TIMER: usize = 3;
const SLIDE_MS: f32 = 180.0;
const FADE_MS: f32 = 120.0;
/// Cuộn bám theo đích, đi được 63% quãng đường sau chừng này mili giây.
const SCROLL_MS: f32 = 55.0;
const WM_SETFONT: u32 = 0x0030;

#[derive(Debug)]
struct Slide {
    toggle: Toggle,
    from: f32,
    start: u32,
}

#[derive(Debug)]
pub struct State {
    pub hwnd: Handle,
    pub page: Page,
    pub view: View,
    pub layout: Layout,
    pub scale: f32,
    /// Chiều cao phần bên trong cửa sổ, tính bằng điểm.
    pub view_h: f32,
    pub scroll: f32,
    pub target: f32,
    pub mouse: Option<(f32, f32)>,
    hot: u64,
    pub pressed: u16,
    /// Điều khiển có tiêu điểm gần nhất, giữ cả khi cửa sổ mất tiêu điểm để trả lại đúng chỗ.
    pub focus: u16,
    pub active: bool,
    /// Vừa dùng bàn phím: chỉ lúc đó mới hiện vòng chọn trên nút.
    pub keyboard: bool,
    pub toast: Option<String>,
    /// Đang kéo thanh cuộn: khoảng cách từ con trỏ tới đầu núm.
    pub drag: Option<f32>,
    /// Trạng thái thật của tự khởi động, hỏi ở luồng nền.
    pub startup: Option<bool>,
    pub running: Vec<App>,
    dark: bool,
    contrast: bool,
    motion: bool,
    shown_at: Option<u32>,
    frame_at: u32,
    slides: Vec<Slide>,
    children: Vec<Child>,
    fonts: Rc<Fonts>,
    logo: Logo,
    icons: Vec<Handle>,
    icons_for: (Vec<String>, i32),
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static BUFFER: RefCell<Option<Buffer>> = const { RefCell::new(None) };
    static FIELD_BRUSH: Cell<Handle> = const { Cell::new(ptr::null_mut()) };
}

pub fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn start(hwnd: Handle, cfg: EnViRuntimeConfig, scale: f32) {
    let mut state = State {
        hwnd,
        page: Page::Typing,
        view: View::default(),
        layout: Layout::default(),
        scale,
        view_h: WINDOW_H,
        scroll: 0.0,
        target: 0.0,
        mouse: None,
        hot: 0,
        pressed: 0,
        focus: Page::Typing.id(),
        active: false,
        keyboard: false,
        toast: None,
        drag: None,
        startup: None,
        running: Vec::new(),
        dark: false,
        contrast: false,
        motion: false,
        shown_at: None,
        frame_at: 0,
        slides: Vec::new(),
        children: Vec::new(),
        fonts: Rc::new(Fonts::new(scale)),
        logo: Logo::load(),
        icons: Vec::new(),
        icons_for: (Vec::new(), 0),
    };
    state.view.elevated = system::is_admin();
    state.adopt(cfg);
    // Chuyển động chỉ bật sau khi dựng xong, để cửa sổ mới mở không nhấp nháy.
    STATE.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            *slot = Some(state);
        }
    });
}

pub fn stop() {
    let old = STATE.with(|cell| cell.try_borrow_mut().ok().and_then(|mut slot| slot.take()));
    if let Some(state) = old {
        free_icons(&state.icons);
    }
    BUFFER.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut() {
            *slot = None;
        }
    });
    let brush = FIELD_BRUSH.with(|cell| cell.replace(ptr::null_mut()));
    // SAFETY: cọ do `dress` tạo; DeleteObject bỏ qua handle rỗng.
    unsafe {
        let _ = DeleteObject(brush);
    }
}

fn free_icons(icons: &[Handle]) {
    for icon in icons.iter().filter(|i| !i.is_null()) {
        // SAFETY: biểu tượng do PrivateExtractIconsW tạo, chỉ cửa sổ này giữ.
        unsafe {
            let _ = DestroyIcon(*icon);
        }
    }
}

impl State {
    /// Nhận cài đặt mới đọc từ đĩa. Bật gõ và tự khởi động lấy theo trạng thái thật đang chạy.
    pub fn adopt(&mut self, mut cfg: EnViRuntimeConfig) {
        cfg.vietnamese_enabled = super::live_enabled();
        if let Some(on) = self.startup {
            cfg.launch_at_login = on;
        }
        let now = system::ticks();
        for toggle in Toggle::ALL {
            let (old, new) = (toggle.get(&self.view.cfg), toggle.get(&cfg));
            if old != new && self.motion {
                let from = self
                    .knob(toggle, now)
                    .unwrap_or_else(|| f32::from(u8::from(old)));
                self.slides.retain(|s| s.toggle != toggle);
                self.slides.push(Slide {
                    toggle,
                    from,
                    start: now,
                });
            }
        }
        self.view.cfg = cfg;
        if self
            .view
            .selected_macro
            .is_some_and(|i| i >= self.view.cfg.macros.len())
        {
            self.view.selected_macro = None;
        }
    }

    fn knob(&self, toggle: Toggle, now: u32) -> Option<f32> {
        let slide = self.slides.iter().find(|s| s.toggle == toggle)?;
        let t = (now.wrapping_sub(slide.start) as f32 / SLIDE_MS).min(1.0);
        let to = f32::from(u8::from(toggle.get(&self.view.cfg)));
        Some(slide.from + (to - slide.from) * (1.0 - (1.0 - t).powi(3)))
    }

    fn shown(&self, now: u32) -> f32 {
        self.shown_at
            .map_or(1.0, |at| (now.wrapping_sub(at) as f32 / FADE_MS).min(1.0))
    }

    pub fn most_scroll(&self) -> f32 {
        (self.layout.height - self.view_h).max(0.0)
    }

    pub fn scrolled(&self) -> i32 {
        (self.scroll * self.scale).round() as i32
    }

    /// Dòng nào đang nằm dưới con trỏ: chỉ khi đổi mới phải vẽ lại.
    fn under_mouse(&self) -> u64 {
        let Some((x, y)) = self.mouse else {
            return 0;
        };
        let reacts = |kind: &Kind| {
            matches!(
                kind,
                Kind::RowBack { .. }
                    | Kind::Segment { .. }
                    | Kind::Dropdown
                    | Kind::Button { .. }
                    | Kind::Remove { .. }
            )
        };
        let sides = self.layout.side.iter().map(|e| (e, y));
        let body = self.layout.body.iter().map(|e| (e, y + self.scroll));
        let seed = 1 + u64::from(x >= WINDOW_W - 14.0);
        sides
            .chain(body)
            .enumerate()
            .filter(|(_, (e, y))| reacts(&e.kind) && e.rect.contains(x, *y))
            .fold(seed, |sum, (i, _)| {
                sum.wrapping_mul(8191).wrapping_add(i as u64 + 3)
            })
    }

    fn load_icons(&mut self) {
        let size = (24.0 * self.scale).round() as i32;
        let wanted = (self.view.cfg.bypass_apps.clone(), size);
        if self.page != Page::Apps || self.icons_for == wanted {
            return;
        }
        free_icons(&self.icons);
        let found: Vec<App> = wanted
            .0
            .iter()
            .map(|exe| apps::find(exe, &self.running))
            .collect();
        self.icons = found
            .iter()
            .map(|app| apps::icon(&app.path, size))
            .collect();
        self.view.app_names = found.into_iter().map(|app| app.name).collect();
        self.icons_for = wanted;
    }

    /// Đọc lại danh sách app đang mở; chỉ làm khi trang Ứng dụng đang hiện.
    pub fn list_running(&mut self) {
        if self.page != Page::Apps {
            return;
        }
        let picked = self.running.get(self.view.picked).map(|a| a.exe.clone());
        self.running = apps::running();
        let taken = &self.view.cfg.bypass_apps;
        self.running
            .retain(|app| !taken.iter().any(|b| b.eq_ignore_ascii_case(&app.exe)));
        self.view.running = self.running.iter().map(|a| a.name.clone()).collect();
        self.view.picked = picked
            .and_then(|exe| self.running.iter().position(|a| a.exe == exe))
            .unwrap_or(0);
    }

    fn rebuild(&mut self) {
        self.load_icons();
        let fonts = Rc::clone(&self.fonts);
        self.layout = layout::build(
            self.page,
            &self.view,
            text::current(),
            self.view_h,
            fonts.as_ref(),
        );
        self.target = self.target.clamp(0.0, self.most_scroll());
        self.scroll = self.scroll.clamp(0.0, self.most_scroll());
        self.hot = self.under_mouse();
    }

    pub fn show_page(&mut self, page: Page) {
        self.page = page;
        self.view.selected_macro = None;
        self.scroll = 0.0;
        self.target = 0.0;
        self.list_running();
        if self.motion {
            self.shown_at = Some(system::ticks());
        }
    }

    /// Đổi tỉ lệ DPI và trả lại bộ phông cũ để bên gọi giữ sống cho tới sau khi `relayout()` gắn phông mới.
    pub fn set_scale(&mut self, scale: f32) -> Rc<Fonts> {
        self.scale = scale;
        std::mem::replace(&mut self.fonts, Rc::new(Fonts::new(scale)))
    }
}

/// Đổi màu theo Sáng / Tối và các lựa chọn trợ năng của Windows.
pub fn dress() {
    let Some((hwnd, dark)) = with(|st| {
        st.dark = system::is_dark(st.view.cfg.appearance);
        st.contrast = system::high_contrast();
        (st.hwnd, st.dark)
    }) else {
        return;
    };
    system::dress_window(hwnd, dark);
    // SAFETY: cọ cũ chỉ bị xóa sau khi cọ mới đã thay chỗ.
    unsafe {
        let brush = CreateSolidBrush(colorref(palette(dark).window));
        let old = FIELD_BRUSH.with(|cell| cell.replace(brush));
        let _ = DeleteObject(old);
    }
    repaint_fields();
}

pub fn allow_motion() {
    let on = system::wants_motion();
    with(|st| st.motion = on);
}

fn repaint_fields() {
    let fields = with(|st| {
        let fields = st.children.iter().filter(|c| c.field.is_some());
        fields.map(|c| c.hwnd).collect::<Vec<_>>()
    });
    for hwnd in fields.unwrap_or_default() {
        // SAFETY: ô chữ do cửa sổ này tạo, cùng luồng.
        unsafe {
            let _ = InvalidateRect(hwnd, ptr::null(), 1);
        }
    }
}

/// Màu chữ và nền ô nhập, trả lời WM_CTLCOLOREDIT.
pub fn color_field(dc: Handle) -> isize {
    let dark = with(|st| st.dark).unwrap_or(false);
    let colors = palette(dark);
    // SAFETY: `dc` do Windows đưa trong WM_CTLCOLOREDIT.
    unsafe {
        let _ = SetTextColor(dc, colorref(colors.text.over(colors.window)));
        let _ = SetBkColor(dc, colorref(colors.window));
    }
    FIELD_BRUSH.with(Cell::get) as isize
}

/// Dựng lại trang theo dữ liệu hiện có. Điều khiển còn dùng thì giữ nguyên, nên chữ đang nhập
/// dở và tiêu điểm không mất.
pub fn relayout() {
    let Some((hwnd, mut old, widgets, scale, scrolled, h, font, nav)) = with(|st| {
        st.rebuild();
        let font = st.fonts.get(Font::Body);
        (
            st.hwnd,
            std::mem::take(&mut st.children),
            st.layout.widgets.clone(),
            st.scale,
            st.scrolled(),
            (st.view_h * st.scale).round() as i32,
            font,
            st.page.id(),
        )
    }) else {
        return;
    };
    let order = old.len() != widgets.len() || old.iter().zip(&widgets).any(|(c, w)| c.id != w.id);

    // Nút sắp biến mất hoặc sắp bị khóa mà đang giữ tiêu điểm thì bàn phím sẽ kẹt: dời đi trước.
    // SAFETY: chỉ hỏi và đặt tiêu điểm trong cửa sổ của luồng này.
    unsafe {
        let focused = GetFocus();
        let holder = old.iter().find(|c| c.hwnd == focused && !focused.is_null());
        let stays = |c: &Child| widgets.iter().any(|w| w.id == c.id && w.enabled);
        if holder.is_some_and(|c| !stays(c)) {
            if let Some(target) = old.iter().find(|c| c.id == nav) {
                let _ = SetFocus(target.hwnd);
            }
        }
    }

    let mut children = Vec::with_capacity(widgets.len());
    for widget in &widgets {
        let kept = old.iter().position(|c| c.id == widget.id);
        let mut child = match kept {
            Some(at) => old.swap_remove(at),
            None => create(hwnd, widget),
        };
        update(&mut child, widget);
        if child.field.is_some() {
            // SAFETY: phông sống cùng `Fonts`; đổi tỉ lệ thì dựng lại trang nên ô nhận phông mới.
            unsafe {
                let _ = SendMessageW(child.hwnd, WM_SETFONT, font as usize, 0);
            }
        }
        children.push(child);
    }
    for child in old {
        // SAFETY: điều khiển không còn trên trang; DestroyWindow bỏ qua handle rỗng.
        unsafe {
            let _ = DestroyWindow(child.hwnd);
            let _ = DestroyWindow(child.label);
        }
    }
    place(&mut children, &widgets, scale, scrolled, h, order);
    with(|st| st.children = children);
    render();
    keep_moving();
}

/// Vẽ cả cửa sổ vào bộ đệm rồi yêu cầu chép lại ra màn hình.
pub fn render() {
    let drawn = STATE.with(|cell| {
        let guard = cell.try_borrow().ok()?;
        let st = guard.as_ref()?;
        draw(st)?;
        let h = (st.view_h * st.scale).round() as i32;
        let shown = |c: &&Child| c.field.is_none() && c.placed.bottom > 0 && c.placed.top < h;
        let children = st.children.iter().filter(shown).map(|c| c.hwnd);
        Some((st.hwnd, children.collect::<Vec<_>>()))
    });
    let Some((hwnd, children)) = drawn else {
        return;
    };
    // SAFETY: HWND của chính cửa sổ này và con của nó; không xóa nền nên không nháy.
    unsafe {
        let _ = InvalidateRect(hwnd, ptr::null(), 0);
        for child in children {
            let _ = InvalidateRect(child, ptr::null(), 0);
        }
    }
}

fn draw(st: &State) -> Option<()> {
    let now = system::ticks();
    let knobs: Vec<_> = Toggle::ALL
        .into_iter()
        .filter_map(|t| Some((t, st.knob(t, now)?)))
        .collect();
    let field_focused = Field::ALL.iter().any(|f| f.id() == st.focus);
    let ring = st.active && (st.keyboard || field_focused);
    let look = Look {
        dark: st.dark,
        contrast: st.contrast,
        mouse: st.mouse,
        pressed: st.pressed,
        focus: if ring { st.focus } else { 0 },
        scroll: st.scrolled() as f32 / st.scale,
        shown: st.shown(now),
        toast: st.toast.as_deref(),
        knobs: &knobs,
        logo: &st.logo,
        icons: &st.icons,
        cfg: &st.view.cfg,
    };
    let w = (WINDOW_W * st.scale).round() as i32;
    let h = (st.view_h * st.scale).round() as i32;
    BUFFER.with(|cell| {
        let mut slot = cell.try_borrow_mut().ok()?;
        if !slot.as_ref().is_some_and(|b| (b.w, b.h) == (w, h)) {
            *slot = Buffer::new(w, h);
        }
        let mut canvas = Canvas {
            buffer: slot.as_ref()?,
            fonts: &st.fonts,
            scale: st.scale,
            scrolled: st.scrolled(),
        };
        paint::draw(&mut canvas, &st.layout, &look, st.view_h);
        Some(())
    })
}

/// Chép bộ đệm ra một HDC; (x, y) là gốc của HDC đó trong cửa sổ.
pub fn copy(to: Handle, x: i32, y: i32, rect: &RECT) {
    BUFFER.with(|cell| {
        if let Ok(slot) = cell.try_borrow() {
            if let Some(buffer) = slot.as_ref() {
                let from = RECT {
                    left: rect.left + x,
                    top: rect.top + y,
                    right: rect.right + x,
                    bottom: rect.bottom + y,
                };
                buffer.copy(to, rect.left, rect.top, &from);
            }
        }
    });
}

/// Bật đồng hồ nếu còn thứ đang chuyển động.
pub fn keep_moving() {
    let busy = with(|st| {
        let busy = st.scroll != st.target || st.shown_at.is_some() || !st.slides.is_empty();
        if busy && st.frame_at == 0 {
            st.frame_at = system::ticks().max(1);
            return Some(st.hwnd);
        }
        None
    });
    if let Some(Some(hwnd)) = busy {
        // SAFETY: đồng hồ của chính cửa sổ này.
        unsafe {
            let _ = SetTimer(hwnd, FRAME_TIMER, 10, None);
        }
    }
}

/// Một khung hình.
pub fn frame() {
    let now = system::ticks();
    let Some((hwnd, moved, idle)) = with(|st| {
        let passed = now.wrapping_sub(st.frame_at).min(100) as f32;
        st.frame_at = now.max(1);
        let before = st.scrolled();
        let left = st.target - st.scroll;
        if left.abs() < 0.4 || !st.motion {
            st.scroll = st.target;
        } else {
            st.scroll += left * (1.0 - (-passed / SCROLL_MS).exp());
        }
        if st.shown(now) >= 1.0 {
            st.shown_at = None;
        }
        st.slides
            .retain(|s| (now.wrapping_sub(s.start) as f32) < SLIDE_MS);
        let idle = st.scroll == st.target && st.shown_at.is_none() && st.slides.is_empty();
        if idle {
            st.frame_at = 0;
        }
        st.hot = st.under_mouse();
        (st.hwnd, before != st.scrolled(), idle)
    }) else {
        return;
    };
    if idle {
        // SAFETY: đồng hồ của chính cửa sổ này.
        unsafe {
            let _ = KillTimer(hwnd, FRAME_TIMER);
        }
    }
    if moved {
        move_children();
    }
    render();
}

/// Đặt lại điều khiển theo vị trí cuộn mới.
pub fn move_children() {
    let Some((mut children, widgets, scale, scrolled, h)) = with(|st| {
        (
            std::mem::take(&mut st.children),
            // Mượn tạm bố cục thay vì chép: hàm này chạy mỗi khung hình.
            std::mem::take(&mut st.layout.widgets),
            st.scale,
            st.scrolled(),
            (st.view_h * st.scale).round() as i32,
        )
    }) else {
        return;
    };
    place(&mut children, &widgets, scale, scrolled, h, false);
    with(|st| {
        st.children = children;
        st.layout.widgets = widgets;
    });
}

pub fn scroll_to(target: f32, at_once: bool) {
    with(|st| {
        st.target = target.clamp(0.0, st.most_scroll());
        if at_once {
            st.scroll = st.target;
        }
    });
    if at_once {
        move_children();
        render();
    }
    keep_moving();
}

pub fn scroll_by(delta: f32) {
    if let Some(target) = with(|st| st.target + delta) {
        scroll_to(target, false);
    }
}

/// Bàn phím vừa tới một điều khiển nằm ngoài khung nhìn thì cuộn tới đó.
pub fn reveal(id: u16) {
    let target = with(|st| {
        let widget = st.layout.widgets.iter().find(|w| w.id == id && !w.fixed)?;
        let Rect { y, h, .. } = widget.rect;
        let (low, high) = (y + h + 24.0 - st.view_h, y - 24.0);
        // Điều khiển đầu trang: cuộn hẳn lên để thấy cả tiêu đề.
        let high = if high < 80.0 { 0.0 } else { high };
        (st.target < low)
            .then_some(low)
            .or((st.target > high).then_some(high))
    });
    if let Some(Some(target)) = target {
        scroll_to(target, false);
    }
}

/// Ghi vị trí chuột mới; trả về `true` nếu có gì đó sáng lên hoặc tắt đi.
pub fn hover(mouse: Option<(f32, f32)>) -> bool {
    with(|st| {
        st.mouse = mouse;
        let hot = st.under_mouse();
        std::mem::replace(&mut st.hot, hot) != hot
    })
    .unwrap_or(false)
}

pub fn child(id: u16) -> Option<Handle> {
    with(|st| st.children.iter().find(|c| c.id == id).map(|c| c.hwnd)).flatten()
}

pub fn read_field(field: Field) -> String {
    let Some(hwnd) = child(field.id()) else {
        return String::new();
    };
    // SAFETY: bộ đệm dài hơn độ dài Windows vừa báo một ký tự cho số 0 cuối.
    unsafe {
        let len = GetWindowTextLengthW(hwnd).max(0) + 1;
        let mut buffer = vec![0u16; len as usize];
        let _ = GetWindowTextW(hwnd, buffer.as_mut_ptr(), len);
        narrow(&buffer).trim().to_owned()
    }
}

/// Xóa trắng các ô và đưa con trỏ về ô đầu, để nhập liền mục kế.
pub fn clear_fields(fields: &[Field]) {
    let empty = [0u16];
    let handles: Vec<Handle> = fields.iter().filter_map(|f| child(f.id())).collect();
    // SAFETY: ô chữ của chính cửa sổ này, chuỗi rỗng kết thúc bằng 0.
    unsafe {
        for hwnd in &handles {
            let _ = SetWindowTextW(*hwnd, empty.as_ptr());
        }
        if let Some(first) = handles.first() {
            let _ = SetFocus(*first);
        }
    }
}
