// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Hỏi Windows: sáng / tối, ngôn ngữ, tương phản cao, giảm chuyển động, tỉ lệ màn hình.

use std::ffi::c_void;
use std::ptr;

use super::canvas::colorref;
use super::ffi::*;
use crate::settings::palette::palette;
use crate::settings::text;
use envi_runtime::{Appearance, UiLanguage};

const SYSTEM32_ONLY: u32 = 0x0000_0800;

/// Tìm hàm trong thư viện hệ thống; bản Windows cũ thiếu hàm thì trả về `None`.
/// `name` phải kết thúc bằng 0.
fn system_function(library: &str, name: &[u8]) -> Option<*const c_void> {
    let file = wide(library);
    // SAFETY: hai chuỗi kết thúc bằng 0; thư viện hệ thống giữ tới hết tiến trình nên địa chỉ luôn đúng.
    let found = unsafe {
        let module = LoadLibraryExW(file.as_ptr(), ptr::null_mut(), SYSTEM32_ONLY);
        if module.is_null() {
            return None;
        }
        GetProcAddress(module, name.as_ptr())
    };
    (!found.is_null()).then_some(found)
}

fn system_is_dark() -> bool {
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const REG_DWORD_ONLY: u32 = 0x0000_0010;
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("AppsUseLightTheme");
    let (mut data, mut size) = (1u32, 4u32);
    // SAFETY: `data` rộng đúng 4 byte như `size` báo.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            REG_DWORD_ONLY,
            ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    status == 0 && data == 0
}

pub fn is_dark(choice: Appearance) -> bool {
    match choice {
        Appearance::Light => false,
        Appearance::Dark => true,
        Appearance::System => system_is_dark(),
    }
}

/// Theo hệ thống: Windows tiếng Việt, hoặc định dạng vùng là Việt Nam (nhiều máy ở Việt Nam
/// để Windows tiếng Anh nhưng vùng Việt Nam).
pub fn use_language(choice: UiLanguage) {
    let english = match choice {
        UiLanguage::Vietnamese => false,
        UiLanguage::English => true,
        UiLanguage::Auto => {
            const VIETNAMESE: u16 = 0x2A;
            let mut region = [0u16; 85];
            // SAFETY: bộ đệm dài đúng LOCALE_NAME_MAX_LENGTH như đã báo.
            let shown = unsafe {
                let _ = GetUserDefaultLocaleName(region.as_mut_ptr(), 85);
                GetUserDefaultUILanguage()
            };
            shown & 0x3FF != VIETNAMESE && !narrow(&region).to_ascii_lowercase().starts_with("vi")
        }
    };
    text::set_english(english);
}

pub fn high_contrast() -> bool {
    let mut info = HIGHCONTRASTW {
        size: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        flags: 0,
        scheme: ptr::null_mut(),
    };
    // SAFETY: cấu trúc ra đúng kích thước đã khai báo.
    let ok = unsafe {
        SystemParametersInfoW(
            0x0042,
            info.size,
            (&mut info as *mut HIGHCONTRASTW).cast(),
            0,
        )
    };
    ok != 0 && info.flags & 1 != 0
}

/// Người dùng tắt "Hiệu ứng hoạt họa" trong Windows thì bỏ mọi chuyển động.
pub fn wants_motion() -> bool {
    let mut on = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION ghi đúng một BOOL.
    unsafe {
        let _ = SystemParametersInfoW(0x1042, 0, (&mut on as *mut i32).cast(), 0);
    }
    on != 0
}

/// Số dòng mỗi nấc lăn chuột.
pub fn wheel_lines() -> u32 {
    let mut lines = 3u32;
    // SAFETY: SPI_GETWHEELSCROLLLINES ghi đúng một UINT.
    unsafe {
        let _ = SystemParametersInfoW(0x0068, 0, (&mut lines as *mut u32).cast(), 0);
    }
    lines
}

pub fn is_admin() -> bool {
    // SAFETY: hàm không nhận tham số.
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn ticks() -> u32 {
    // SAFETY: hàm không nhận tham số.
    unsafe { GetTickCount() }
}

/// Tỉ lệ của màn hình đang chứa cửa sổ; Windows cũ thì lấy chung cho cả máy.
pub fn scale_of(hwnd: Handle) -> f32 {
    let dpi = match system_function("user32.dll", b"GetDpiForWindow\0") {
        Some(found) if !hwnd.is_null() => {
            // SAFETY: GetDpiForWindow nhận một HWND và trả về UINT.
            unsafe {
                let ask = std::mem::transmute::<
                    *const c_void,
                    unsafe extern "system" fn(Handle) -> u32,
                >(found);
                ask(hwnd)
            }
        }
        _ => {
            const LOGPIXELSY: i32 = 90;
            // SAFETY: DC màn hình được trả lại ngay.
            unsafe {
                let dc = GetDC(ptr::null_mut());
                let dpi = GetDeviceCaps(dc, LOGPIXELSY);
                let _ = ReleaseDC(ptr::null_mut(), dc);
                dpi.unsigned_abs()
            }
        }
    };
    if (72..=768).contains(&dpi) {
        dpi as f32 / 96.0
    } else {
        1.0
    }
}

/// Cỡ cửa sổ kể cả thanh tiêu đề để phần bên trong rộng đúng `w` × `h`.
pub fn outer_size(w: i32, h: i32, style: u32, scale: f32) -> (i32, i32) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    // SAFETY: `rect` hợp lệ; chữ ký đúng theo tài liệu AdjustWindowRectExForDpi.
    unsafe {
        if let Some(found) = system_function("user32.dll", b"AdjustWindowRectExForDpi\0") {
            let adjust = std::mem::transmute::<
                *const c_void,
                unsafe extern "system" fn(*mut RECT, u32, i32, u32, u32) -> i32,
            >(found);
            let _ = adjust(&mut rect, style, 0, 0, (scale * 96.0).round() as u32);
        } else {
            let _ = AdjustWindowRectEx(&mut rect, style, 0, 0);
        }
    }
    (rect.right - rect.left, rect.bottom - rect.top)
}

/// Phần màn hình trừ thanh tác vụ.
pub fn work_area(hwnd: Handle) -> RECT {
    let mut info = MONITORINFO {
        size: std::mem::size_of::<MONITORINFO>() as u32,
        monitor: RECT::default(),
        work: RECT::default(),
        flags: 0,
    };
    // SAFETY: cấu trúc ra đúng kích thước đã khai báo; 1 = màn hình chính nếu không tìm thấy.
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, 1), &mut info);
    }
    info.work
}

fn windows_build() -> u32 {
    let mut info = OSVERSIONINFOW {
        size: std::mem::size_of::<OSVERSIONINFOW>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    if let Some(found) = system_function("ntdll.dll", b"RtlGetVersion\0") {
        // SAFETY: RtlGetVersion chỉ ghi vào cấu trúc đã khai báo đúng kích thước.
        unsafe {
            let ask = std::mem::transmute::<
                *const c_void,
                unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32,
            >(found);
            let _ = ask(&mut info);
        }
    }
    info.build
}

/// Thanh tiêu đề, góc bo và menu xổ xuống theo Sáng / Tối.
pub fn dress_window(hwnd: Handle, dark: bool) {
    const DARK_TITLE: u32 = 20;
    const CORNERS: u32 = 33;
    const CAPTION_COLOR: u32 = 35;
    if let Some(found) = system_function("dwmapi.dll", b"DwmSetWindowAttribute\0") {
        for (attribute, value) in [
            (DARK_TITLE, u32::from(dark)),
            (CORNERS, 2),
            (CAPTION_COLOR, colorref(palette(dark).window)),
        ] {
            // SAFETY: mỗi thuộc tính trên nhận đúng 4 byte; Windows cũ không biết thì chỉ báo lỗi.
            unsafe {
                let set = std::mem::transmute::<
                    *const c_void,
                    unsafe extern "system" fn(Handle, u32, *const c_void, u32) -> i32,
                >(found);
                let _ = set(hwnd, attribute, (&value as *const u32).cast(), 4);
            }
        }
    }
    dress_menus(dark);
}

/// Menu chuẩn chỉ đổi màu qua hai hàm không có tên trong uxtheme.dll (số 135 và 136), có từ
/// Windows 10 bản 18362; bản cũ hơn dùng số 135 cho việc khác nên phải kiểm phiên bản.
fn dress_menus(dark: bool) {
    if windows_build() < 18_362 {
        return;
    }
    let file = wide("uxtheme.dll");
    // SAFETY: số thứ tự hàm được truyền dưới dạng con trỏ nhỏ (MAKEINTRESOURCE); kiểm rỗng trước khi gọi.
    unsafe {
        let module = LoadLibraryExW(file.as_ptr(), ptr::null_mut(), SYSTEM32_ONLY);
        if module.is_null() {
            return;
        }
        let mode = GetProcAddress(module, 135usize as *const u8);
        let flush = GetProcAddress(module, 136usize as *const u8);
        if mode.is_null() || flush.is_null() {
            return;
        }
        let set_mode =
            std::mem::transmute::<*const c_void, unsafe extern "system" fn(i32) -> i32>(mode);
        let flush = std::mem::transmute::<*const c_void, unsafe extern "system" fn()>(flush);
        // 2 = luôn tối, 3 = luôn sáng.
        let _ = set_mode(if dark { 2 } else { 3 });
        flush();
    }
}
