// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Khai báo Win32 dùng cho cửa sổ Cài đặt. Chỉ khai báo, không có logic.
#![allow(non_snake_case)]

use std::ffi::c_void;

pub type Handle = *mut c_void;
pub type TimerProc = unsafe extern "system" fn(Handle, u32, usize, u32);
pub type WndProc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Debug)]
pub struct MSG {
    pub hwnd: Handle,
    pub message: u32,
    pub w_param: usize,
    pub l_param: isize,
    pub time: u32,
    pub pt: POINT,
}

#[repr(C)]
#[derive(Debug)]
pub struct WNDCLASSW {
    pub style: u32,
    pub proc: Option<WndProc>,
    pub class_extra: i32,
    pub window_extra: i32,
    pub instance: Handle,
    pub icon: Handle,
    pub cursor: Handle,
    pub background: Handle,
    pub menu_name: *const u16,
    pub class_name: *const u16,
}

#[repr(C)]
#[derive(Debug)]
pub struct TRACKMOUSEEVENT {
    pub size: u32,
    pub flags: u32,
    pub hwnd_track: Handle,
    pub hover_time: u32,
}

#[repr(C)]
#[derive(Debug)]
pub struct PAINTSTRUCT {
    pub hdc: Handle,
    pub erase: i32,
    pub rect: RECT,
    pub restore: i32,
    pub update: i32,
    pub reserved: [u8; 32],
}

#[repr(C)]
#[derive(Debug)]
pub struct DRAWITEMSTRUCT {
    pub ctl_type: u32,
    pub ctl_id: u32,
    pub item_id: u32,
    pub action: u32,
    pub state: u32,
    pub hwnd: Handle,
    pub hdc: Handle,
    pub rect: RECT,
    pub data: usize,
}

#[repr(C)]
#[derive(Debug)]
pub struct MONITORINFO {
    pub size: u32,
    pub monitor: RECT,
    pub work: RECT,
    pub flags: u32,
}

#[repr(C)]
#[derive(Debug)]
pub struct HIGHCONTRASTW {
    pub size: u32,
    pub flags: u32,
    pub scheme: *mut u16,
}

/// BITMAPINFOHEADER; ảnh 32 bit không cần bảng màu theo sau.
#[repr(C)]
#[derive(Debug, Default)]
pub struct BITMAPINFOHEADER {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bits: u16,
    pub compression: u32,
    pub image_size: u32,
    pub x_per_meter: i32,
    pub y_per_meter: i32,
    pub used: u32,
    pub important: u32,
}

#[repr(C)]
#[derive(Debug)]
pub struct GdiplusStartupInput {
    pub version: u32,
    pub callback: *const c_void,
    pub no_thread: i32,
    pub no_codecs: i32,
}

#[repr(C)]
#[derive(Debug)]
pub struct POINTF {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Debug)]
pub struct OPENFILENAMEW {
    pub size: u32,
    pub owner: Handle,
    pub instance: Handle,
    pub filter: *const u16,
    pub custom_filter: *mut u16,
    pub max_custom: u32,
    pub filter_index: u32,
    pub file: *mut u16,
    pub max_file: u32,
    pub file_title: *mut u16,
    pub max_title: u32,
    pub initial_dir: *const u16,
    pub title: *const u16,
    pub flags: u32,
    pub file_offset: u16,
    pub file_extension: u16,
    pub default_ext: *const u16,
    pub custom_data: isize,
    pub hook: *const c_void,
    pub template: *const u16,
    pub reserved: *mut c_void,
    pub reserved2: u32,
    pub flags_ex: u32,
}

#[repr(C)]
#[derive(Debug)]
pub struct OSVERSIONINFOW {
    pub size: u32,
    pub major: u32,
    pub minor: u32,
    pub build: u32,
    pub platform: u32,
    pub service_pack: [u16; 128],
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(class: *const WNDCLASSW) -> u16;
    pub fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: Handle,
    ) -> Handle;
    pub fn DefWindowProcW(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
    pub fn SendMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> isize;
    pub fn PostMessageW(hwnd: Handle, msg: u32, w: usize, l: isize) -> i32;
    pub fn IsDialogMessageW(dialog: Handle, msg: *mut MSG) -> i32;
    pub fn SetWindowTextW(hwnd: Handle, text: *const u16) -> i32;
    pub fn GetWindowTextW(hwnd: Handle, text: *mut u16, max: i32) -> i32;
    pub fn GetWindowTextLengthW(hwnd: Handle) -> i32;
    pub fn GetClientRect(hwnd: Handle, rect: *mut RECT) -> i32;
    pub fn MapWindowPoints(from: Handle, to: Handle, points: *mut POINT, count: u32) -> i32;
    pub fn ShowWindow(hwnd: Handle, cmd: i32) -> i32;
    pub fn SetForegroundWindow(hwnd: Handle) -> i32;
    pub fn DestroyWindow(hwnd: Handle) -> i32;
    pub fn IsWindowVisible(hwnd: Handle) -> i32;
    pub fn IsIconic(hwnd: Handle) -> i32;
    pub fn IsChild(parent: Handle, child: Handle) -> i32;
    pub fn GetWindow(hwnd: Handle, cmd: u32) -> Handle;
    pub fn GetAncestor(hwnd: Handle, flags: u32) -> Handle;
    pub fn GetFocus() -> Handle;
    pub fn SetFocus(hwnd: Handle) -> Handle;
    pub fn EnableWindow(hwnd: Handle, on: i32) -> i32;
    pub fn GetWindowLongW(hwnd: Handle, index: i32) -> i32;
    pub fn SetWindowLongW(hwnd: Handle, index: i32, value: i32) -> i32;
    pub fn SetWindowPos(
        hwnd: Handle,
        after: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flags: u32,
    ) -> i32;
    pub fn BeginDeferWindowPos(count: i32) -> Handle;
    pub fn DeferWindowPos(
        defer: Handle,
        hwnd: Handle,
        after: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flags: u32,
    ) -> Handle;
    pub fn EndDeferWindowPos(defer: Handle) -> i32;
    pub fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    pub fn DestroyIcon(icon: Handle) -> i32;
    pub fn CreateIconFromResourceEx(
        bits: *const u8,
        size: u32,
        icon: i32,
        version: u32,
        w: i32,
        h: i32,
        flags: u32,
    ) -> Handle;
    pub fn PrivateExtractIconsW(
        file: *const u16,
        index: i32,
        w: i32,
        h: i32,
        icons: *mut Handle,
        ids: *mut u32,
        count: u32,
        flags: u32,
    ) -> u32;
    pub fn DrawIconEx(
        dc: Handle,
        x: i32,
        y: i32,
        icon: Handle,
        w: i32,
        h: i32,
        step: u32,
        brush: Handle,
        flags: u32,
    ) -> i32;
    pub fn GetDC(hwnd: Handle) -> Handle;
    pub fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
    pub fn AdjustWindowRectEx(rect: *mut RECT, style: u32, menu: i32, ex_style: u32) -> i32;
    pub fn BeginPaint(hwnd: Handle, paint: *mut PAINTSTRUCT) -> Handle;
    pub fn EndPaint(hwnd: Handle, paint: *const PAINTSTRUCT) -> i32;
    pub fn InvalidateRect(hwnd: Handle, rect: *const RECT, erase: i32) -> i32;
    pub fn SetTimer(hwnd: Handle, id: usize, millis: u32, proc: Option<TimerProc>) -> usize;
    pub fn KillTimer(hwnd: Handle, id: usize) -> i32;
    pub fn GetCursorPos(point: *mut POINT) -> i32;
    pub fn SetCursor(cursor: Handle) -> Handle;
    pub fn TrackMouseEvent(event: *mut TRACKMOUSEEVENT) -> i32;
    pub fn ScreenToClient(hwnd: Handle, point: *mut POINT) -> i32;
    pub fn WindowFromPoint(point: POINT) -> Handle;
    pub fn SetCapture(hwnd: Handle) -> Handle;
    pub fn ReleaseCapture() -> i32;
    pub fn GetKeyState(key: i32) -> i16;
    pub fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, flags: u32) -> i32;
    pub fn MonitorFromWindow(hwnd: Handle, flags: u32) -> Handle;
    pub fn GetMonitorInfoW(monitor: Handle, info: *mut MONITORINFO) -> i32;
    pub fn CreatePopupMenu() -> Handle;
    pub fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Handle,
        rect: *const c_void,
    ) -> i32;
    pub fn DestroyMenu(menu: Handle) -> i32;
    pub fn DrawTextW(dc: Handle, text: *const u16, len: i32, rect: *mut RECT, flags: u32) -> i32;
    pub fn EnumWindows(proc: unsafe extern "system" fn(Handle, isize) -> i32, param: isize) -> i32;
    pub fn GetWindowThreadProcessId(hwnd: Handle, pid: *mut u32) -> u32;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
    pub fn GetTextFaceW(dc: Handle, count: i32, name: *mut u16) -> i32;
    pub fn GetTextExtentPoint32W(dc: Handle, text: *const u16, len: i32, size: *mut POINT) -> i32;
    pub fn CreateCompatibleDC(dc: Handle) -> Handle;
    pub fn DeleteDC(dc: Handle) -> i32;
    pub fn CreateDIBSection(
        dc: Handle,
        info: *const BITMAPINFOHEADER,
        usage: u32,
        bits: *mut *mut c_void,
        section: Handle,
        offset: u32,
    ) -> Handle;
    pub fn SelectObject(dc: Handle, object: Handle) -> Handle;
    pub fn DeleteObject(object: Handle) -> i32;
    pub fn SetBkMode(dc: Handle, mode: i32) -> i32;
    pub fn SetBkColor(dc: Handle, color: u32) -> u32;
    pub fn SetTextColor(dc: Handle, color: u32) -> u32;
    pub fn CreateSolidBrush(color: u32) -> Handle;
    pub fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
    pub fn BitBlt(
        to: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        from: Handle,
        from_x: i32,
        from_y: i32,
        op: u32,
    ) -> i32;
}

#[link(name = "gdiplus")]
extern "system" {
    pub fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
    pub fn GdipCreateFromHDC(dc: Handle, graphics: *mut Handle) -> i32;
    pub fn GdipDeleteGraphics(graphics: Handle) -> i32;
    pub fn GdipFlush(graphics: Handle, intention: i32) -> i32;
    pub fn GdipSetSmoothingMode(graphics: Handle, mode: i32) -> i32;
    pub fn GdipSetPixelOffsetMode(graphics: Handle, mode: i32) -> i32;
    pub fn GdipSetInterpolationMode(graphics: Handle, mode: i32) -> i32;
    pub fn GdipCreateSolidFill(color: u32, brush: *mut Handle) -> i32;
    pub fn GdipCreateLineBrush(
        from: *const POINTF,
        to: *const POINTF,
        first: u32,
        second: u32,
        wrap: i32,
        brush: *mut Handle,
    ) -> i32;
    pub fn GdipDeleteBrush(brush: Handle) -> i32;
    pub fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut Handle) -> i32;
    pub fn GdipDeletePen(pen: Handle) -> i32;
    pub fn GdipCreatePath(mode: i32, path: *mut Handle) -> i32;
    pub fn GdipDeletePath(path: Handle) -> i32;
    pub fn GdipAddPathArc(
        path: Handle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        start: f32,
        sweep: f32,
    ) -> i32;
    pub fn GdipClosePathFigure(path: Handle) -> i32;
    pub fn GdipFillPath(graphics: Handle, brush: Handle, path: Handle) -> i32;
    pub fn GdipDrawPath(graphics: Handle, pen: Handle, path: Handle) -> i32;
    pub fn GdipLoadImageFromStream(stream: Handle, image: *mut Handle) -> i32;
    pub fn GdipDisposeImage(image: Handle) -> i32;
    pub fn GdipDrawImageRect(
        graphics: Handle,
        image: Handle,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> Handle;
    pub fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> Handle;
    pub fn GetProcAddress(module: Handle, name: *const u8) -> *const c_void;
    pub fn GetUserDefaultUILanguage() -> u16;
    pub fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    pub fn GetTickCount() -> u32;
    pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    pub fn CloseHandle(object: Handle) -> i32;
    pub fn QueryFullProcessImageNameW(
        process: Handle,
        flags: u32,
        name: *mut u16,
        size: *mut u32,
    ) -> i32;
    pub fn SearchPathW(
        path: *const u16,
        file: *const u16,
        extension: *const u16,
        len: u32,
        buffer: *mut u16,
        part: *mut *mut u16,
    ) -> u32;
    pub fn GetCurrentProcess() -> Handle;
    pub fn SetProcessWorkingSetSize(process: Handle, min: usize, max: usize) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegGetValueW(
        key: isize,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> i32;
}

#[link(name = "version")]
extern "system" {
    pub fn GetFileVersionInfoSizeW(file: *const u16, handle: *mut u32) -> u32;
    pub fn GetFileVersionInfoW(file: *const u16, handle: u32, len: u32, data: *mut c_void) -> i32;
    pub fn VerQueryValueW(
        block: *const c_void,
        path: *const u16,
        value: *mut *mut c_void,
        len: *mut u32,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    pub fn IsUserAnAdmin() -> i32;
}

#[link(name = "shlwapi")]
extern "system" {
    pub fn SHCreateMemStream(data: *const u8, len: u32) -> Handle;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(options: *mut OPENFILENAMEW) -> i32;
    pub fn GetSaveFileNameW(options: *mut OPENFILENAMEW) -> i32;
}

/// Chuỗi UTF-16 kết thúc bằng 0 cho Win32.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Chuỗi Win32 trả về, dừng ở số 0 đầu tiên.
pub fn narrow(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}
