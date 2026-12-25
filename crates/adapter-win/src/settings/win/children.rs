// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Điều khiển thật của Windows nằm dưới hình vẽ: tạo, cập nhật tên và trạng thái, đặt chỗ.

use std::ptr;

use super::canvas::to_pixels;
use super::ffi::*;
use crate::settings::layout::Widget;
use crate::settings::model::Field;

const WS_CHILD_VISIBLE: u32 = 0x5000_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const WS_GROUP: u32 = 0x0002_0000;
const BS_OWNERDRAW_NOTIFY: u32 = 0x0000_400B;
const ES_AUTOHSCROLL: u32 = 0x0080;
const GWL_STYLE: i32 = -16;
const EM_SETCUEBANNER: u32 = 0x1501;
/// Không tự vẽ lại, không chép ảnh cũ, không giành tiêu điểm: mình vẽ lại một lần cho cả trang.
const QUIET_MOVE: u32 = 0x0008 | 0x0010 | 0x0100 | 0x0200;
const KEEP_ORDER: u32 = 0x0004;

#[derive(Debug)]
pub struct Child {
    pub id: u16,
    pub hwnd: Handle,
    /// Nhãn vô hình đứng ngay trước ô chữ: trình đọc màn hình lấy đó làm tên ô.
    pub label: Handle,
    pub field: Option<Field>,
    pub name: String,
    pub placed: RECT,
    pub enabled: bool,
}

pub fn create(parent: Handle, widget: &Widget) -> Child {
    let class = wide(if widget.field.is_some() {
        "EDIT"
    } else {
        "BUTTON"
    });
    let name = wide(&widget.name);
    let empty = [0u16];
    let style = style_of(widget)
        | WS_CHILD_VISIBLE
        | if widget.field.is_some() {
            ES_AUTOHSCROLL
        } else {
            BS_OWNERDRAW_NOTIFY
        };
    // SAFETY: các chuỗi kết thúc bằng 0 và sống tới hết lời gọi; Windows hủy con cùng cửa sổ cha.
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let make = |class: *const u16, title: *const u16, style: u32, id: usize| {
            CreateWindowExW(
                0,
                class,
                title,
                style,
                0,
                0,
                0,
                0,
                parent,
                id as Handle,
                instance,
                ptr::null_mut(),
            )
        };
        let (label, title) = if widget.field.is_some() {
            let label = wide("STATIC");
            (
                make(label.as_ptr(), name.as_ptr(), WS_CHILD_VISIBLE, 0),
                empty.as_ptr(),
            )
        } else {
            (ptr::null_mut(), name.as_ptr())
        };
        Child {
            id: widget.id,
            hwnd: make(class.as_ptr(), title, style, usize::from(widget.id)),
            label,
            field: widget.field,
            // Rỗng để lượt cập nhật ngay sau đó ghi chữ gợi ý cho ô nhập.
            name: String::new(),
            placed: RECT::default(),
            enabled: true,
        }
    }
}

fn style_of(widget: &Widget) -> u32 {
    let group = if widget.starts_group { WS_GROUP } else { 0 };
    let tab = if widget.tab_stop { WS_TABSTOP } else { 0 };
    group | tab
}

pub fn update(child: &mut Child, widget: &Widget) {
    // SAFETY: `child.hwnd` do `create` tạo và chưa bị hủy; chuỗi sống tới hết lời gọi.
    unsafe {
        if child.name != widget.name {
            let name = wide(&widget.name);
            if child.field.is_some() {
                let _ = SetWindowTextW(child.label, name.as_ptr());
                let _ = SendMessageW(child.hwnd, EM_SETCUEBANNER, 1, name.as_ptr() as isize);
            } else {
                let _ = SetWindowTextW(child.hwnd, name.as_ptr());
            }
            child.name.clone_from(&widget.name);
        }
        let old = GetWindowLongW(child.hwnd, GWL_STYLE) as u32;
        let new = old & !(WS_TABSTOP | WS_GROUP) | style_of(widget);
        if old != new {
            let _ = SetWindowLongW(child.hwnd, GWL_STYLE, new as i32);
        }
        if child.enabled != widget.enabled {
            let _ = EnableWindow(child.hwnd, i32::from(widget.enabled));
            child.enabled = widget.enabled;
        }
    }
}

/// Đặt điều khiển con đúng chỗ. Hàng nằm ngoài khung nhìn cả trước lẫn sau thì bỏ qua,
/// để danh sách dài vẫn cuộn mượt.
pub fn place(
    children: &mut [Child],
    layout: &[Widget],
    scale: f32,
    scrolled: i32,
    h: i32,
    order: bool,
) {
    let visible = |r: &RECT| r.bottom > 0 && r.top < h && r.right > r.left;
    // SAFETY: mọi HWND do cửa sổ này tạo; DeferWindowPos trả rỗng thì chuyển sang đặt từng cái.
    unsafe {
        let mut batch = BeginDeferWindowPos(children.len() as i32 * 2);
        let mut after: Handle = ptr::null_mut();
        for (child, widget) in children.iter_mut().zip(layout) {
            let fixed = if widget.fixed { 0 } else { scrolled };
            let r = to_pixels(widget.rect, scale, fixed);
            if !order && (child.placed == r || !(visible(&child.placed) || visible(&r))) {
                continue;
            }
            child.placed = r;
            let flags = QUIET_MOVE | if order { 0 } else { KEEP_ORDER };
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            for (hwnd, w, h) in [(child.label, 0, 0), (child.hwnd, w, h)] {
                if hwnd.is_null() {
                    continue;
                }
                if !batch.is_null() {
                    batch = DeferWindowPos(batch, hwnd, after, r.left, r.top, w, h, flags);
                }
                if batch.is_null() {
                    let _ = SetWindowPos(hwnd, after, r.left, r.top, w, h, flags);
                }
                after = hwnd;
            }
            if child.field.is_some() {
                let _ = InvalidateRect(child.hwnd, ptr::null(), 1);
            }
        }
        if !batch.is_null() {
            let _ = EndDeferWindowPos(batch);
        }
    }
}
