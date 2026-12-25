// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Vẽ lên bộ đệm: GDI+ cho hình bo tròn, GDI cho chữ (ClearType rõ hơn chữ GDI+ ở cỡ nhỏ).

use std::cell::RefCell;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use super::ffi::*;
use crate::settings::ico;
use crate::settings::layout::{Align, Font, Measure, Rect};
use crate::settings::palette::{Rgb, Shade};

const SRCCOPY: u32 = 0x00CC_0020;
const ICON_FILE: &[u8] = include_bytes!("../../../../../packaging/windows/EnVi.ico");

/// `COLORREF` của GDI xếp ngược thứ tự đỏ – xanh dương.
pub fn colorref(color: Rgb) -> u32 {
    color.0.swap_bytes() >> 8
}

fn argb(shade: Shade) -> u32 {
    ((shade.alpha.clamp(0.0, 1.0) * 255.0).round() as u32) << 24 | shade.color.0
}

pub fn solid(color: Rgb) -> Shade {
    Shade { color, alpha: 1.0 }
}

fn start_gdiplus() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let mut token = 0usize;
    let input = GdiplusStartupInput {
        version: 1,
        callback: ptr::null(),
        no_thread: 0,
        no_codecs: 0,
    };
    // SAFETY: hai con trỏ trỏ tới biến còn sống; GDI+ được giữ tới khi tiến trình kết thúc.
    unsafe {
        let _ = GdiplusStartup(&mut token, &input, ptr::null_mut());
    }
}

/// Ảnh cả cửa sổ. Mọi thứ vẽ ở đây trước rồi mới chép ra màn hình một lần nên không nháy.
#[derive(Debug)]
pub struct Buffer {
    dc: Handle,
    bitmap: Handle,
    before: Handle,
    graphics: Handle,
    pub w: i32,
    pub h: i32,
}

impl Buffer {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        start_gdiplus();
        let info = BITMAPINFOHEADER {
            size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            width: w.max(1),
            // Âm: dòng đầu nằm trên cùng.
            height: -h.max(1),
            planes: 1,
            bits: 32,
            ..BITMAPINFOHEADER::default()
        };
        // SAFETY: `info` hợp lệ; mọi handle được kiểm rỗng và giải phóng trong Drop.
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits = ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, ptr::null_mut(), 0);
            if bitmap.is_null() {
                let _ = DeleteDC(dc);
                return None;
            }
            let before = SelectObject(dc, bitmap);
            let mut graphics = ptr::null_mut();
            let _ = GdipCreateFromHDC(dc, &mut graphics);
            let _ = GdipSetSmoothingMode(graphics, 4);
            // Toạ độ nguyên trùng mép pixel, cạnh thẳng không bị mờ.
            let _ = GdipSetPixelOffsetMode(graphics, 4);
            let _ = GdipSetInterpolationMode(graphics, 7);
            let _ = SetBkMode(dc, 1);
            Some(Self {
                dc,
                bitmap,
                before,
                graphics,
                w,
                h,
            })
        }
    }

    /// Chép phần `rect` (theo toạ độ cửa sổ) ra `to` tại (x, y).
    pub fn copy(&self, to: Handle, x: i32, y: i32, rect: &RECT) {
        // SAFETY: `to` là HDC Windows vừa đưa trong WM_PAINT / WM_DRAWITEM.
        unsafe {
            let _ = BitBlt(
                to,
                x,
                y,
                rect.right - rect.left,
                rect.bottom - rect.top,
                self.dc,
                rect.left,
                rect.top,
                SRCCOPY,
            );
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: các handle do `new` tạo, chỉ giải phóng một lần; trả bitmap cũ trước khi xóa.
        unsafe {
            if !self.graphics.is_null() {
                let _ = GdipDeleteGraphics(self.graphics);
            }
            let _ = SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Phông theo một tỉ lệ màn hình; đổi tỉ lệ thì tạo bộ mới.
#[derive(Debug)]
pub struct Fonts {
    dc: Handle,
    scale: f32,
    made: RefCell<Vec<(Font, Handle)>>,
}

impl Fonts {
    pub fn new(scale: f32) -> Self {
        Self {
            // SAFETY: DC bộ nhớ chỉ dùng để đo chữ, giải phóng trong Drop.
            dc: unsafe { CreateCompatibleDC(ptr::null_mut()) },
            scale,
            made: RefCell::new(Vec::new()),
        }
    }

    pub fn get(&self, font: Font) -> Handle {
        let mut made = self.made.borrow_mut();
        if let Some((_, handle)) = made.iter().find(|(f, _)| *f == font) {
            return *handle;
        }
        // Phông Windows 11 trước, không có thì phông Windows 10.
        let (size, weight, faces): (f32, i32, &[&str]) = match font {
            Font::Title => (22.0, 700, &["Segoe UI Variable Display", "Segoe UI"]),
            Font::Brand => (16.0, 700, &["Segoe UI Variable Text", "Segoe UI"]),
            Font::Heading | Font::Strong => (
                13.0,
                600,
                &["Segoe UI Variable Text Semibold", "Segoe UI Semibold"],
            ),
            Font::Body => (13.0, 400, &["Segoe UI Variable Text", "Segoe UI"]),
            Font::Small => (11.0, 400, &["Segoe UI Variable Small", "Segoe UI"]),
            Font::Icon(size) => (
                f32::from(size),
                400,
                &["Segoe Fluent Icons", "Segoe MDL2 Assets"],
            ),
        };
        let height = -(size * self.scale).round() as i32;
        let mut handle = ptr::null_mut();
        for face in faces {
            handle = make_font(face, height, weight);
            if self.really_is(handle, face) || Some(face) == faces.last() {
                break;
            }
            // SAFETY: phông vừa tạo, chưa được chọn vào DC nào.
            unsafe {
                let _ = DeleteObject(handle);
            }
        }
        made.push((font, handle));
        handle
    }

    /// Thiếu phông thì Windows lặng lẽ thay phông khác: hỏi lại tên để biết.
    fn really_is(&self, font: Handle, face: &str) -> bool {
        let mut name = [0u16; 64];
        // SAFETY: `name` dài 64 ký tự như đã báo; trả phông cũ lại cho DC.
        unsafe {
            let old = SelectObject(self.dc, font);
            let _ = GetTextFaceW(self.dc, 64, name.as_mut_ptr());
            let _ = SelectObject(self.dc, old);
        }
        narrow(&name).eq_ignore_ascii_case(face)
    }
}

fn make_font(face: &str, height: i32, weight: i32) -> Handle {
    let name = wide(face);
    // SAFETY: `name` kết thúc bằng 0 và sống tới hết lời gọi. 1 = bộ chữ mặc định, 5 = ClearType.
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            name.as_ptr(),
        )
    }
}

impl Measure for Fonts {
    fn width(&self, text: &str, font: Font) -> f32 {
        let handle = self.get(font);
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut size = POINT::default();
        // SAFETY: SIZE có cùng bố cục với POINT; độ dài đúng số phần tử của `units`.
        unsafe {
            let old = SelectObject(self.dc, handle);
            let _ = GetTextExtentPoint32W(self.dc, units.as_ptr(), units.len() as i32, &mut size);
            let _ = SelectObject(self.dc, old);
        }
        size.x as f32 / self.scale
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        // SAFETY: không phông nào còn được chọn: mọi chỗ dùng đều trả phông cũ ngay sau khi vẽ.
        unsafe {
            for (_, handle) in self.made.borrow().iter() {
                let _ = DeleteObject(*handle);
            }
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Biểu tượng EnVi, vẽ được ở mọi cỡ mà vẫn mịn.
#[derive(Debug)]
pub struct Logo(Handle);

impl Logo {
    pub fn load() -> Self {
        start_gdiplus();
        let mut image = ptr::null_mut();
        if let Some(png) = ico::best_image(ICON_FILE, 256) {
            // SAFETY: SHCreateMemStream chép dữ liệu; GDI+ tự giữ luồng đó, ảnh sống tới hết tiến trình.
            unsafe {
                let stream = SHCreateMemStream(png.as_ptr(), png.len() as u32);
                if !stream.is_null() {
                    let _ = GdipLoadImageFromStream(stream, &mut image);
                }
            }
        }
        Self(image)
    }
}

impl Drop for Logo {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: handle ảnh do `GdipLoadImageFromStream` cấp phát, giải phóng một lần khi đóng Cài đặt.
            unsafe {
                let _ = GdipDisposeImage(self.0);
            }
        }
    }
}

/// Biểu tượng cho thanh tiêu đề và Alt + Tab.
pub fn window_icon(size: i32) -> Handle {
    let Some(png) = ico::best_image(ICON_FILE, size.unsigned_abs()) else {
        return ptr::null_mut();
    };
    // SAFETY: `png` là một ảnh trọn vẹn trong tệp .ico; 0x30000 là phiên bản định dạng duy nhất.
    unsafe {
        CreateIconFromResourceEx(
            png.as_ptr(),
            png.len() as u32,
            1,
            0x0003_0000,
            size,
            size,
            0,
        )
    }
}

/// Đổi toạ độ điểm sang pixel rồi vẽ.
#[derive(Debug)]
pub struct Canvas<'a> {
    pub buffer: &'a Buffer,
    pub fonts: &'a Fonts,
    pub scale: f32,
    /// Số pixel đã cuộn.
    pub scrolled: i32,
}

impl Canvas<'_> {
    /// Làm tròn từng mép chứ không làm tròn bề rộng, để hai hình kề nhau không hở.
    pub fn pixels(&self, rect: Rect) -> RECT {
        to_pixels(rect, self.scale, self.scrolled)
    }

    /// `shrink`: số pixel lùi vào mỗi cạnh; nét bút rộng 1 lùi 0,5 để không nhòe ra hai pixel.
    fn path(&self, rect: Rect, top: f32, bottom: f32, shrink: f32) -> Handle {
        let r = self.pixels(rect);
        let (x, y) = (r.left as f32 + shrink, r.top as f32 + shrink);
        let w = (r.right - r.left) as f32 - 2.0 * shrink;
        let h = (r.bottom - r.top) as f32 - 2.0 * shrink;
        let mut path = ptr::null_mut();
        // Cung đường kính 0 là lỗi với GDI+: góc vuông dùng cung rất nhỏ.
        let size = |radius: f32| (radius * self.scale * 2.0).min(w).min(h).max(0.01);
        let (t, b) = (size(top), size(bottom));
        // SAFETY: `path` được kiểm rỗng trước khi dùng; nơi gọi giải phóng.
        unsafe {
            if GdipCreatePath(0, &mut path) == 0 && !path.is_null() {
                let _ = GdipAddPathArc(path, x, y, t, t, 180.0, 90.0);
                let _ = GdipAddPathArc(path, x + w - t, y, t, t, 270.0, 90.0);
                let _ = GdipAddPathArc(path, x + w - b, y + h - b, b, b, 0.0, 90.0);
                let _ = GdipAddPathArc(path, x, y + h - b, b, b, 90.0, 90.0);
                let _ = GdipClosePathFigure(path);
            }
        }
        path
    }

    fn fill_path(&self, path: Handle, brush: Handle) {
        // SAFETY: hai handle do GDI+ tạo, mỗi cái giải phóng đúng một lần tại đây.
        unsafe {
            if !path.is_null() {
                if !brush.is_null() {
                    let _ = GdipFillPath(self.buffer.graphics, brush, path);
                }
                let _ = GdipDeletePath(path);
            }
            if !brush.is_null() {
                let _ = GdipDeleteBrush(brush);
            }
        }
    }

    pub fn round(&self, rect: Rect, radius: f32, color: Shade) {
        self.round_ends(rect, radius, radius, color);
    }

    pub fn round_ends(&self, rect: Rect, top: f32, bottom: f32, color: Shade) {
        let mut brush = ptr::null_mut();
        // SAFETY: `brush` là biến ra hợp lệ.
        unsafe {
            let _ = GdipCreateSolidFill(argb(color), &mut brush);
        }
        self.fill_path(self.path(rect, top, bottom, 0.0), brush);
    }

    pub fn gradient(&self, rect: Rect, radius: f32, top: Rgb, bottom: Rgb) {
        let r = self.pixels(rect);
        let point = |y: i32| POINTF {
            x: r.left as f32,
            y: y as f32,
        };
        let mut brush = ptr::null_mut();
        // SAFETY: hai điểm khác nhau và còn sống; 3 = lật gương để mép không lem màu đầu kia.
        unsafe {
            let _ = GdipCreateLineBrush(
                &point(r.top),
                &point(r.bottom),
                argb(solid(top)),
                argb(solid(bottom)),
                3,
                &mut brush,
            );
        }
        self.fill_path(self.path(rect, radius, radius, 0.0), brush);
    }

    pub fn outline(&self, rect: Rect, radius: f32, width: f32, color: Shade) {
        let width = (width * self.scale).round().max(1.0);
        let path = self.path(rect, radius, radius, width / 2.0);
        let mut pen = ptr::null_mut();
        // SAFETY: `pen` và `path` được kiểm rỗng, giải phóng đúng một lần.
        unsafe {
            let _ = GdipCreatePen1(argb(color), width, 2, &mut pen);
            if !path.is_null() {
                if !pen.is_null() {
                    let _ = GdipDrawPath(self.buffer.graphics, pen, path);
                }
                let _ = GdipDeletePath(path);
            }
            if !pen.is_null() {
                let _ = GdipDeletePen(pen);
            }
        }
    }

    pub fn text(&self, rect: Rect, text: &str, font: Font, color: Rgb, align: Align) {
        // Một dòng, giữa theo chiều dọc, không hiểu "&" là phím tắt, quá dài thì thêm "…".
        const FLAGS: u32 = 0x0004 | 0x0020 | 0x0800 | 0x8000;
        let mut r = self.pixels(rect);
        let units: Vec<u16> = text.encode_utf16().collect();
        let center = u32::from(align == Align::Center);
        // SAFETY: độ dài đúng số phần tử của `units`; trả phông cũ lại cho DC sau khi vẽ.
        unsafe {
            // GDI+ có thể còn lệnh chưa vẽ xong lên cùng bộ đệm.
            let _ = GdipFlush(self.buffer.graphics, 1);
            let old = SelectObject(self.buffer.dc, self.fonts.get(font));
            let _ = SetTextColor(self.buffer.dc, colorref(color));
            let _ = DrawTextW(
                self.buffer.dc,
                units.as_ptr(),
                units.len() as i32,
                &mut r,
                FLAGS | center,
            );
            let _ = SelectObject(self.buffer.dc, old);
        }
    }

    pub fn glyph(&self, rect: Rect, glyph: char, size: u8, color: Rgb) {
        let mut text = [0u8; 4];
        let text = glyph.encode_utf8(&mut text);
        self.text(rect, text, Font::Icon(size), color, Align::Center);
    }

    pub fn logo(&self, rect: Rect, logo: &Logo) {
        if logo.0.is_null() {
            return;
        }
        let r = self.pixels(rect);
        // SAFETY: ảnh sống tới hết tiến trình.
        unsafe {
            let _ = GdipDrawImageRect(
                self.buffer.graphics,
                logo.0,
                r.left as f32,
                r.top as f32,
                (r.right - r.left) as f32,
                (r.bottom - r.top) as f32,
            );
        }
    }

    pub fn icon(&self, rect: Rect, icon: Handle) {
        let r = self.pixels(rect);
        // SAFETY: `icon` do cửa sổ giữ tới khi đổi danh sách; 3 = vẽ cả ảnh lẫn phần trong suốt.
        unsafe {
            let _ = GdipFlush(self.buffer.graphics, 1);
            let _ = DrawIconEx(
                self.buffer.dc,
                r.left,
                r.top,
                icon,
                r.right - r.left,
                r.bottom - r.top,
                0,
                ptr::null_mut(),
                3,
            );
        }
    }

    pub fn finish(&self) {
        // SAFETY: `graphics` sống cùng bộ đệm.
        unsafe {
            let _ = GdipFlush(self.buffer.graphics, 1);
        }
    }
}

pub fn to_pixels(rect: Rect, scale: f32, scrolled: i32) -> RECT {
    let px = |v: f32| (v * scale).round() as i32;
    RECT {
        left: px(rect.x),
        top: px(rect.y) - scrolled,
        right: px(rect.right()),
        bottom: px(rect.bottom()) - scrolled,
    }
}
