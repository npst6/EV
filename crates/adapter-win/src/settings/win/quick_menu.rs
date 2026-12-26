// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Bảng điều khiển nhanh khi bấm chuột phải vào biểu tượng khay hệ thống Windows 11.
//! Dùng chung renderer GDI+ + `DwmSetWindowAttribute` (bo góc, Sáng/Tối, 0 WebView, mở < 5 ms).

use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use envi_runtime::Appearance;
use ime_protocol::InputMethod;

use super::canvas::{solid, Buffer, Canvas, Fonts, Logo};
use super::ffi::*;
use super::system;
use crate::settings::layout::{Align, Font, Rect};
use crate::settings::palette::{palette, Rgb, Shade};
use crate::settings::tr;

const CLASS: &str = "EnViQuickPopupClass";
const WM_DESTROY: u32 = 0x0002;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_COMMAND: u32 = 0x0111;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONUP: u32 = 0x0202;
const CS_DROPSHADOW: u32 = 0x0002_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const SPI_GETWORKAREA: u32 = 0x0030;

const POPUP_W: f32 = 264.0;
const PAD: f32 = 12.0;

#[derive(Clone)]
pub struct QuickMenuModel {
    pub tray_hwnd: Handle,
    pub enabled: bool,
    pub method: InputMethod,
    pub hotkey_label: String,
    pub update_tag: String,
    pub update_busy: bool,
    pub is_admin: bool,
    pub appearance: Appearance,
    pub cmd_toggle: usize,
    pub cmd_telex: usize,
    pub cmd_vni: usize,
    pub cmd_viqr: usize,
    pub cmd_update: usize,
    pub cmd_tcvn3_uni: usize,
    pub cmd_vni_uni: usize,
    pub cmd_strip: usize,
    pub cmd_upper: usize,
    pub cmd_lower: usize,
    pub cmd_elevate: usize,
    pub cmd_settings: usize,
    pub cmd_exit: usize,
}

#[derive(Clone, Copy)]
struct HitItem {
    rect: Rect,
    cmd: usize,
    close_after: bool,
    kind: HitKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitKind {
    Toggle,
    Method(InputMethod),
    Update,
    Row(&'static str),
    HalfBtn(&'static str),
    FooterSettings,
    FooterExit,
}

struct PopupState {
    hwnd: Handle,
    model: QuickMenuModel,
    items: Vec<HitItem>,
    height: f32,
    hover: Option<usize>,
    scale: f32,
    logo: Logo,
}

thread_local! {
    static POPUP: RefCell<Option<PopupState>> = const { RefCell::new(None) };
}

fn build_layout(m: &QuickMenuModel) -> (Vec<HitItem>, f32) {
    let mut items = Vec::with_capacity(14);
    let inner_w = POPUP_W - PAD * 2.0;
    let mut y = PAD;

    // 1. Thẻ đầu: Logo EnVi + trạng thái + công tắc Việt/Anh
    items.push(HitItem {
        rect: Rect::new(PAD, y, inner_w, 46.0),
        cmd: m.cmd_toggle,
        close_after: false,
        kind: HitKind::Toggle,
    });
    y += 54.0;

    // 2. Thanh chọn phân đoạn 1-click: Telex · VNI · VIQR
    let seg_w = (inner_w - 6.0) / 3.0;
    for (i, (method, cmd)) in [
        (InputMethod::Telex, m.cmd_telex),
        (InputMethod::Vni, m.cmd_vni),
        (InputMethod::Viqr, m.cmd_viqr),
    ]
    .into_iter()
    .enumerate()
    {
        items.push(HitItem {
            rect: Rect::new(PAD + 3.0 + (i as f32) * seg_w, y + 3.0, seg_w, 26.0),
            cmd,
            close_after: false,
            kind: HitKind::Method(method),
        });
    }
    y += 40.0;

    // 3. Nút cập nhật nổi màu xanh (chỉ hiện khi có bản mới)
    if !m.update_tag.is_empty() {
        items.push(HitItem {
            rect: Rect::new(PAD, y, inner_w, 30.0),
            cmd: m.cmd_update,
            close_after: true,
            kind: HitKind::Update,
        });
        y += 38.0;
    }

    // 4. Các công cụ chuyển mã nhanh 1-click
    for (label, cmd) in [
        ("TCVN3 (ABC) → Unicode", m.cmd_tcvn3_uni),
        ("VNI Windows → Unicode", m.cmd_vni_uni),
        (
            tr("Loại bỏ dấu tiếng Việt", "Remove Tone Marks"),
            m.cmd_strip,
        ),
    ] {
        items.push(HitItem {
            rect: Rect::new(PAD, y, inner_w, 28.0),
            cmd,
            close_after: true,
            kind: HitKind::Row(label),
        });
        y += 30.0;
    }

    // Hàng đôi: CHỮ HOA · chữ thường
    let half_w = (inner_w - 6.0) / 2.0;
    items.push(HitItem {
        rect: Rect::new(PAD, y + 2.0, half_w, 26.0),
        cmd: m.cmd_upper,
        close_after: true,
        kind: HitKind::HalfBtn(tr("CHỮ HOA", "UPPERCASE")),
    });
    items.push(HitItem {
        rect: Rect::new(PAD + half_w + 6.0, y + 2.0, half_w, 26.0),
        cmd: m.cmd_lower,
        close_after: true,
        kind: HitKind::HalfBtn(tr("chữ thường", "lowercase")),
    });
    y += 34.0;

    if !m.is_admin {
        items.push(HitItem {
            rect: Rect::new(PAD, y, inner_w, 28.0),
            cmd: m.cmd_elevate,
            close_after: true,
            kind: HitKind::Row(tr("Chạy quyền quản trị…", "Run as Administrator…")),
        });
        y += 32.0;
    }

    // 5. Thanh chân: Cài đặt… · Thoát
    y += 6.0;
    let set_w = inner_w * 0.62;
    let exit_w = inner_w - set_w - 6.0;
    items.push(HitItem {
        rect: Rect::new(PAD, y, set_w, 30.0),
        cmd: m.cmd_settings,
        close_after: true,
        kind: HitKind::FooterSettings,
    });
    items.push(HitItem {
        rect: Rect::new(PAD + set_w + 6.0, y, exit_w, 30.0),
        cmd: m.cmd_exit,
        close_after: true,
        kind: HitKind::FooterExit,
    });
    y += 30.0 + PAD;

    (items, y)
}

pub fn show(model: QuickMenuModel) {
    // Đóng popup cũ nếu đang mở.
    POPUP.with(|cell| {
        if let Some(old) = cell.borrow_mut().take() {
            // SAFETY: `old.hwnd` do chính EnVi tạo trên cùng luồng UI.
            unsafe {
                let _ = DestroyWindow(old.hwnd);
            }
        }
    });

    let (items, height_pt) = build_layout(&model);
    let dark = system::is_dark(model.appearance);
    let class_w = wide(CLASS);
    let title_w = wide("EnVi");

    // SAFETY: đăng ký lớp cửa sổ và tạo popup không viền chuẩn Win32 trên luồng UI.
    unsafe {
        let h_inst = GetModuleHandleW(ptr::null());
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            proc: Some(popup_proc),
            class_extra: 0,
            window_extra: 0,
            instance: h_inst,
            icon: ptr::null_mut(),
            cursor: LoadCursorW(ptr::null_mut(), 32512usize as *const u16),
            background: ptr::null_mut(),
            menu_name: ptr::null(),
            class_name: class_w.as_ptr(),
        };
        let _ = RegisterClassW(&wc);

        let mut pt = POINT { x: 0, y: 0 };
        let _ = GetCursorPos(&mut pt);
        let scale = system::scale_of(model.tray_hwnd).max(1.0);
        let px_w = (POPUP_W * scale).round() as i32;
        let px_h = (height_pt * scale).round() as i32;

        let mut wa = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut wa as *mut RECT).cast(), 0);
        let x = (pt.x - px_w / 2).clamp(wa.left + 8, (wa.right - px_w - 8).max(wa.left + 8));
        let y = (pt.y - px_h - 10).clamp(wa.top + 8, (wa.bottom - px_h - 8).max(wa.top + 8));

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_w.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP,
            x,
            y,
            px_w,
            px_h,
            ptr::null_mut(),
            ptr::null_mut(),
            h_inst,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        system::dress_window(hwnd, dark);

        POPUP.with(|cell| {
            *cell.borrow_mut() = Some(PopupState {
                hwnd,
                model,
                items,
                height: height_pt,
                hover: None,
                scale,
                logo: Logo::load(),
            });
        });

        let _ = ShowWindow(hwnd, 5);
        let _ = SetForegroundWindow(hwnd);
    }
}

unsafe extern "system" fn popup_proc(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize {
    catch_unwind(AssertUnwindSafe(|| popup_proc_inner(hwnd, msg, w, l))).unwrap_or(0)
}

unsafe fn popup_proc_inner(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_ERASEBKGND => 1,
        WM_ACTIVATE => {
            if (w & 0xFFFF) == 0 {
                let _ = DestroyWindow(hwnd);
            }
            0
        }
        WM_KEYDOWN => {
            if w == 0x1B {
                let _ = DestroyWindow(hwnd);
            }
            0
        }
        WM_MOUSEMOVE => {
            let px = (l as i16) as f32;
            let py = ((l >> 16) as i16) as f32;
            let changed = POPUP.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(st) = guard.as_mut() else {
                    return false;
                };
                let (x, y) = (px / st.scale, py / st.scale);
                let hit = st.items.iter().position(|it| it.rect.contains(x, y));
                if hit != st.hover {
                    st.hover = hit;
                    true
                } else {
                    false
                }
            });
            if changed {
                let _ = InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let px = (l as i16) as f32;
            let py = ((l >> 16) as i16) as f32;
            let action = POPUP.with(|cell| {
                let mut guard = cell.borrow_mut();
                let st = guard.as_mut()?;
                let (x, y) = (px / st.scale, py / st.scale);
                let item = *st.items.iter().find(|it| it.rect.contains(x, y))?;
                match item.kind {
                    HitKind::Toggle => st.model.enabled = !st.model.enabled,
                    HitKind::Method(m) => st.model.method = m,
                    _ => {}
                }
                Some((st.model.tray_hwnd, item.cmd, item.close_after))
            });
            if let Some((tray, cmd, close_after)) = action {
                let _ = PostMessageW(tray, WM_COMMAND, cmd, 0);
                if close_after {
                    let _ = DestroyWindow(hwnd);
                } else {
                    let _ = InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT {
                hdc: ptr::null_mut(),
                erase: 0,
                rect: RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                restore: 0,
                update: 0,
                reserved: [0; 32],
            };
            let dc = BeginPaint(hwnd, &mut ps);
            if !dc.is_null() {
                POPUP.with(|cell| {
                    if let Some(st) = cell.borrow().as_ref() {
                        paint_popup(dc, &ps.rect, st);
                    }
                });
                let _ = EndPaint(hwnd, &ps);
            }
            0
        }
        WM_DESTROY => {
            POPUP.with(|cell| {
                let _ = cell.borrow_mut().take();
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

fn paint_popup(dc: Handle, dirty: &RECT, st: &PopupState) {
    let px_w = (POPUP_W * st.scale).round() as i32;
    let px_h = (st.height * st.scale).round() as i32;
    let Some(buf) = Buffer::new(px_w, px_h) else {
        return;
    };
    let fonts = Fonts::new(st.scale);
    let c = Canvas {
        buffer: &buf,
        fonts: &fonts,
        scale: st.scale,
        scrolled: 0,
    };
    let dark = system::is_dark(st.model.appearance);
    let p = palette(dark);
    let text_main = p.text.over(p.window);
    let text_muted = p.muted.over(p.window);
    let text_card = p.text.over(p.card);
    let text_card_muted = p.muted.over(p.card);
    let seg_active = if dark { Rgb(0x48_484A) } else { Rgb::WHITE };
    let inner_w = POPUP_W - PAD * 2.0;

    // Nền chính & viền mảnh 1px chuẩn Windows 11.
    let full = Rect::new(0.0, 0.0, POPUP_W, st.height);
    c.round(full, 10.0, solid(p.window));
    c.outline(full, 10.0, 1.0, p.line);

    // Rãnh thanh chọn phân đoạn Telex · VNI · VIQR.
    let seg_track = Rect::new(PAD, PAD + 54.0, inner_w, 32.0);
    c.round(seg_track, 8.0, p.button);

    for (idx, item) in st.items.iter().enumerate() {
        let hovered = st.hover == Some(idx);
        match item.kind {
            HitKind::Toggle => {
                c.round(item.rect, 10.0, solid(p.card));
                c.outline(item.rect, 10.0, 1.0, p.line);
                if hovered {
                    c.round(item.rect, 10.0, p.hover);
                }
                c.logo(
                    Rect::new(item.rect.x + 10.0, item.rect.y + 9.0, 28.0, 28.0),
                    &st.logo,
                );
                let status = if st.model.enabled {
                    tr("Tiếng Việt", "Vietnamese")
                } else {
                    tr("Tiếng Anh", "English")
                };
                c.text(
                    Rect::new(item.rect.x + 46.0, item.rect.y + 7.0, 130.0, 18.0),
                    status,
                    Font::Strong,
                    text_card,
                    Align::Left,
                );
                c.text(
                    Rect::new(item.rect.x + 46.0, item.rect.y + 24.0, 130.0, 15.0),
                    &st.model.hotkey_label,
                    Font::Small,
                    text_card_muted,
                    Align::Left,
                );
                // Công tắc trượt 38 × 22
                let sw = Rect::new(item.rect.right() - 48.0, item.rect.y + 12.0, 38.0, 22.0);
                c.round(
                    sw,
                    11.0,
                    if st.model.enabled {
                        solid(p.accent)
                    } else {
                        p.switch_off
                    },
                );
                let knob_x = if st.model.enabled {
                    sw.x + 18.0
                } else {
                    sw.x + 2.0
                };
                c.round(
                    Rect::new(knob_x, sw.y + 2.0, 18.0, 18.0),
                    9.0,
                    solid(Rgb::WHITE),
                );
            }
            HitKind::Method(m) => {
                let active = st.model.method == m;
                if active {
                    c.round(item.rect, 6.0, solid(seg_active));
                } else if hovered {
                    c.round(item.rect, 6.0, p.hover);
                }
                let lbl = match m {
                    InputMethod::Vni => "VNI",
                    InputMethod::Viqr => "VIQR",
                    _ => "Telex",
                };
                c.text(
                    item.rect,
                    lbl,
                    if active { Font::Strong } else { Font::Body },
                    if active { text_main } else { text_muted },
                    Align::Center,
                );
            }
            HitKind::Update => {
                let bg = if hovered {
                    Shade {
                        color: p.accent,
                        alpha: 0.88,
                    }
                } else {
                    solid(p.accent)
                };
                c.round(item.rect, 8.0, bg);
                let txt = if st.model.update_busy {
                    format!(
                        "{} {}…",
                        tr("Đang cập nhật", "Updating"),
                        st.model.update_tag
                    )
                } else {
                    format!(
                        "⬆ {} {}",
                        tr("Cập nhật lên", "Update to"),
                        st.model.update_tag
                    )
                };
                c.text(item.rect, &txt, Font::Strong, Rgb::WHITE, Align::Center);
            }
            HitKind::Row(label) => {
                if hovered {
                    c.round(item.rect, 7.0, p.hover);
                }
                c.text(
                    Rect::new(
                        item.rect.x + 10.0,
                        item.rect.y,
                        item.rect.w - 16.0,
                        item.rect.h,
                    ),
                    label,
                    Font::Body,
                    text_main,
                    Align::Left,
                );
            }
            HitKind::HalfBtn(label) => {
                c.round(item.rect, 7.0, p.button);
                if hovered {
                    c.round(item.rect, 7.0, p.hover);
                }
                c.text(item.rect, label, Font::Small, text_main, Align::Center);
            }
            HitKind::FooterSettings => {
                c.round(item.rect, 8.0, solid(p.card));
                c.outline(item.rect, 8.0, 1.0, p.line);
                if hovered {
                    c.round(item.rect, 8.0, p.hover);
                }
                c.text(
                    item.rect,
                    tr("Cài đặt EnVi…", "EnVi Settings…"),
                    Font::Strong,
                    text_card,
                    Align::Center,
                );
            }
            HitKind::FooterExit => {
                c.round(item.rect, 8.0, p.button);
                if hovered {
                    c.round(item.rect, 8.0, p.hover);
                }
                c.text(
                    item.rect,
                    tr("Thoát", "Quit"),
                    Font::Body,
                    text_muted,
                    Align::Center,
                );
            }
        }
    }

    c.finish();
    buf.copy(dc, 0, 0, dirty);
}
