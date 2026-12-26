// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Cửa sổ thật trên Windows: tạo, nhận thông điệp, và những hàm khay gọi vào.

mod actions;
mod apps;
mod canvas;
mod children;
mod ffi;
mod paint;
pub mod quick_menu;
mod state;
mod system;

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use ffi::*;
use state::with;
pub use system::{is_admin, use_language};

use super::layout::{WINDOW_H, WINDOW_W};
use super::model::{Field, Page};

const CLASS: &str = "EnViSettingsWindowClass";
/// Tiêu đề, nút đóng, nút thu nhỏ; không vẽ đè lên điều khiển con. Không cho kéo cỡ.
const STYLE: u32 = 0x00C0_0000 | 0x0008_0000 | 0x0002_0000 | 0x0200_0000;

const WM_DESTROY: u32 = 0x0002;
const WM_ACTIVATE: u32 = 0x0006;
const WM_SETFOCUS: u32 = 0x0007;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SYSCOLORCHANGE: u32 = 0x0015;
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_SETCURSOR: u32 = 0x0020;
const WM_DRAWITEM: u32 = 0x002B;
const WM_SETICON: u32 = 0x0080;
const WM_KEYDOWN: u32 = 0x0100;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_CTLCOLOREDIT: u32 = 0x0133;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_DPICHANGED: u32 = 0x02E0;
/// Khay vừa bật / tắt gõ tiếng Việt.
const WM_ENABLED: u32 = 0x8001;
/// Có câu thông báo mới trong `STATUS`.
const WM_STATUS: u32 = 0x8002;
const WM_STARTUP: u32 = 0x8003;

static WINDOW: AtomicUsize = AtomicUsize::new(0);
static TRAY: AtomicUsize = AtomicUsize::new(0);
static ENABLED: AtomicBool = AtomicBool::new(true);
static STATUS: Mutex<String> = Mutex::new(String::new());

fn window() -> Handle {
    WINDOW.load(Ordering::Acquire) as Handle
}

fn live_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

fn post(hwnd: Handle, message: u32, w: usize) -> bool {
    if hwnd.is_null() {
        return false;
    }
    // SAFETY: PostMessageW gọi được từ mọi luồng; HWND đã hủy thì chỉ trả lỗi.
    unsafe { PostMessageW(hwnd, message, w, 0) != 0 }
}

fn to_tray(command: usize) {
    let _ = post(TRAY.load(Ordering::Relaxed) as Handle, WM_COMMAND, command);
}

/// Khay gọi mỗi khi đổi trạng thái gõ, kể cả lúc đang giữ khóa trạng thái của nó: chỉ gửi thư.
pub fn show_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    let _ = post(window(), WM_ENABLED, 0);
}

/// Hiện câu thông báo trong cửa sổ; trả về `false` nếu cửa sổ không mở. Gọi được từ mọi luồng.
pub fn show_status(text: &str) -> bool {
    if window().is_null() {
        return false;
    }
    if let Ok(mut slot) = STATUS.lock() {
        text.clone_into(&mut slot);
    }
    post(window(), WM_STATUS, 0)
}

pub fn open(tray: *mut c_void) {
    TRAY.store(tray as usize, Ordering::Relaxed);
    let existing = window();
    if !existing.is_null() {
        const SW_RESTORE: i32 = 9;
        // SAFETY: `WINDOW` về 0 khi cửa sổ bị hủy nên HWND này còn sống.
        unsafe {
            if IsIconic(existing) != 0 {
                let _ = ShowWindow(existing, SW_RESTORE);
            }
            let _ = SetForegroundWindow(existing);
        }
        return;
    }
    create();
}

fn create() {
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    let class = wide(CLASS);
    let cfg = actions::load();
    use_language(cfg.ui_language);
    // SAFETY: các chuỗi sống tới hết lời gọi; HWND được kiểm rỗng trước khi dùng.
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        if !REGISTERED.swap(true, Ordering::Relaxed) {
            const IDC_ARROW: usize = 32512;
            let info = WNDCLASSW {
                style: 0,
                proc: Some(window_proc),
                class_extra: 0,
                window_extra: 0,
                instance,
                icon: ptr::null_mut(),
                cursor: LoadCursorW(ptr::null_mut(), IDC_ARROW as *const u16),
                background: ptr::null_mut(),
                menu_name: ptr::null(),
                class_name: class.as_ptr(),
            };
            let _ = RegisterClassW(&info);
        }
        let title = wide("EnVi");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            STYLE,
            0,
            0,
            100,
            100,
            ptr::null_mut(),
            ptr::null_mut(),
            instance,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }
        WINDOW.store(hwnd as usize, Ordering::Release);
        state::start(hwnd, cfg, system::scale_of(hwnd));
        set_icons(hwnd);
        fit(None);
        actions::refresh_looks();
        state::relayout();
        state::allow_motion();
        // Vẽ xong mới hiện, nên không thấy khung trống.
        const SW_SHOW: i32 = 5;
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    actions::ask_startup(None);
}

fn set_icons(hwnd: Handle) {
    let scale = system::scale_of(hwnd);
    for (kind, size) in [(0usize, 16.0f32), (1, 32.0)] {
        let icon = canvas::window_icon((size * scale).round() as i32);
        // SAFETY: Windows trả lại biểu tượng cũ do mình đặt lần trước; hủy để không rò khi đổi màn hình.
        unsafe {
            let old = SendMessageW(hwnd, WM_SETICON, kind, icon as isize);
            if old != 0 {
                let _ = DestroyIcon(old as Handle);
            }
        }
    }
}

/// Đặt cỡ cửa sổ theo tỉ lệ màn hình; màn hình thấp thì cửa sổ ngắn lại và trang cuộn.
/// `at`: góc trên trái Windows đề nghị khi kéo sang màn hình khác; không có thì đặt giữa.
fn fit(at: Option<(i32, i32)>) {
    let Some((hwnd, scale)) = with(|st| (st.hwnd, st.scale)) else {
        return;
    };
    let area = system::work_area(hwnd);
    let w = (WINDOW_W * scale).round() as i32;
    let full = (WINDOW_H * scale).round() as i32;
    let (outer_w, outer_full) = system::outer_size(w, full, STYLE, scale);
    let frame = outer_full - full;
    let room = area.bottom - area.top;
    let h = if room > 0 {
        full.min((room - frame).max(200))
    } else {
        full
    };
    let outer_h = h + frame;
    with(|st| st.view_h = h as f32 / scale);
    let (x, y) = at.unwrap_or((
        area.left + (area.right - area.left - outer_w) / 2,
        area.top + (room - outer_h) / 2,
    ));
    const NO_ZORDER_NO_ACTIVATE: u32 = 0x0014;
    // SAFETY: cửa sổ của luồng này; không mượn `STATE` lúc gọi vì có thông điệp quay lại.
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            ptr::null_mut(),
            x,
            y,
            outer_w,
            outer_h,
            NO_ZORDER_NO_ACTIVATE,
        );
    }
}

/// Xử lý phím dành cho cửa sổ Cài đặt trước khi vòng lặp chung chuyển đi.
/// `message` là `MSG` của Win32; trả về `true` nếu đã xử lý xong.
pub fn handle_message(message: *mut c_void) -> bool {
    let root = window();
    if root.is_null() || message.is_null() {
        return false;
    }
    let raw = message.cast::<MSG>();
    // SAFETY: khay đưa vào MSG còn sống mà GetMessageW vừa điền, cùng bố cục với `MSG` ở đây.
    let (hwnd, kind, w) = unsafe { ((*raw).hwnd, (*raw).message, (*raw).w_param) };
    // SAFETY: chỉ hỏi quan hệ cha con giữa hai HWND.
    if hwnd != root && unsafe { IsChild(root, hwnd) } == 0 {
        return false;
    }
    let done = match kind {
        WM_KEYDOWN => key_down(w),
        WM_SYSKEYDOWN => {
            with(|st| st.keyboard = true);
            false
        }
        WM_LBUTTONDOWN => {
            if with(|st| std::mem::replace(&mut st.keyboard, false)) == Some(true) {
                state::render();
            }
            false
        }
        // Bánh lăn đi theo tiêu điểm; ô chữ hay nút đang giữ tiêu điểm thì trang vẫn phải cuộn.
        WM_MOUSEWHEEL => {
            wheel(w);
            true
        }
        _ => false,
    };
    // SAFETY: `root` còn sống; IsDialogMessageW lo Tab, mũi tên, Enter, Esc như hộp thoại chuẩn.
    done || unsafe { IsDialogMessageW(root, raw) != 0 }
}

fn key_down(key: usize) -> bool {
    const CONTROL: i32 = 0x11;
    const ALT: i32 = 0x12;
    // SAFETY: hàm chỉ đọc trạng thái phím.
    let held = |key: i32| unsafe { GetKeyState(key) } < 0;
    let (field, page_h, most, was) = with(|st| {
        let field = Field::ALL.iter().any(|f| f.id() == st.focus);
        let was = std::mem::replace(&mut st.keyboard, true);
        (field, st.view_h - 60.0, st.most_scroll(), was)
    })
    .unwrap_or((false, 0.0, 0.0, true));
    if held(CONTROL) {
        let page = key.checked_sub(0x31).and_then(|i| Page::ALL.get(i));
        if let Some(page) = page.filter(|_| !held(ALT)) {
            focus(page.id());
            return true;
        }
        return false;
    }
    if !was {
        state::render();
    }
    match key {
        0x21 => state::scroll_by(-page_h),
        0x22 => state::scroll_by(page_h),
        0x23 if !field => state::scroll_to(most, false),
        0x24 if !field => state::scroll_to(0.0, false),
        0x2E if !field => return actions::delete_focused(),
        _ => return false,
    }
    true
}

fn focus(id: u16) {
    if let Some(hwnd) = state::child(id) {
        // SAFETY: con của cửa sổ này; không mượn `STATE` vì BN_SETFOCUS quay lại ngay.
        unsafe {
            let _ = SetFocus(hwnd);
        }
    }
}

fn wheel(w: usize) {
    let delta = f32::from((w >> 16) as u16 as i16) / 120.0;
    let lines = system::wheel_lines();
    // Đặt "mỗi nấc một trang" thì Windows báo số rất lớn.
    let step = if lines > 50 {
        with(|st| st.view_h - 60.0).unwrap_or(0.0)
    } else {
        lines as f32 * 24.0
    };
    state::scroll_by(-delta * step);
}

/// Vị trí chuột tính bằng điểm; `None` khi chuột ở ngoài hoặc bị cửa sổ khác che.
fn mouse_position() -> Option<(f32, f32)> {
    const GA_ROOT: u32 = 2;
    let root = window();
    let scale = with(|st| st.scale)?;
    let mut point = POINT::default();
    let mut area = RECT::default();
    // SAFETY: các con trỏ trỏ tới biến còn sống.
    unsafe {
        if GetCursorPos(&mut point) == 0 || GetAncestor(WindowFromPoint(point), GA_ROOT) != root {
            return None;
        }
        let _ = ScreenToClient(root, &mut point);
        let _ = GetClientRect(root, &mut area);
    }
    let inside = (0..area.right).contains(&point.x) && (0..area.bottom).contains(&point.y);
    inside.then_some((point.x as f32 / scale, point.y as f32 / scale))
}

fn track_mouse() {
    const CHECK_LEAVE_MS: u32 = 120;
    let mouse = mouse_position();
    // SAFETY: đồng hồ của chính cửa sổ này; chỉ chạy khi chuột đang ở trong.
    unsafe {
        if mouse.is_some() {
            let _ = SetTimer(window(), state::HOVER_TIMER, CHECK_LEAVE_MS, None);
        } else {
            let _ = KillTimer(window(), state::HOVER_TIMER);
        }
    }
    if state::hover(mouse) {
        state::render();
    }
}

/// Nhấn vào thanh cuộn: trúng núm thì kéo, trúng rãnh thì nhảy tới đó.
fn grab_scroll_bar(x: f32, y: f32) {
    let grabbed = with(|st| {
        let thumb = paint::scroll_thumb(st.layout.height, st.view_h, st.scroll)?;
        if x < WINDOW_W - 14.0 {
            return None;
        }
        let inside = (thumb.y..thumb.bottom()).contains(&y);
        st.drag = Some(if inside { y - thumb.y } else { thumb.h / 2.0 });
        Some(())
    });
    if grabbed.flatten().is_some() {
        // SAFETY: nhả ở WM_LBUTTONUP.
        unsafe {
            let _ = SetCapture(window());
        }
        drag_scroll_bar(y);
    }
}

fn drag_scroll_bar(y: f32) {
    let target = with(|st| {
        let grip = st.drag?;
        let thumb = paint::scroll_thumb(st.layout.height, st.view_h, st.scroll)?;
        let track = st.view_h - 16.0 - thumb.h;
        Some((y - grip - 8.0) / track.max(1.0) * st.most_scroll())
    });
    if let Some(target) = target.flatten() {
        state::scroll_to(target, true);
    }
}

fn paint_window(hwnd: Handle) {
    let mut info = PAINTSTRUCT {
        hdc: ptr::null_mut(),
        erase: 0,
        rect: RECT::default(),
        restore: 0,
        update: 0,
        reserved: [0; 32],
    };
    // SAFETY: Begin / EndPaint đi thành cặp trong WM_PAINT.
    unsafe {
        let dc = BeginPaint(hwnd, &mut info);
        if !dc.is_null() {
            state::copy(dc, 0, 0, &info.rect);
        }
        let _ = EndPaint(hwnd, &info);
    }
}

fn paint_child(hwnd: Handle, item: &DRAWITEMSTRUCT) {
    const ODS_SELECTED: u32 = 1;
    let id = item.ctl_id as u16;
    let down = item.state & ODS_SELECTED != 0;
    let changed = with(|st| {
        let next = match (down, st.pressed == id) {
            (true, false) => id,
            (false, true) => 0,
            _ => return false,
        };
        st.pressed = next;
        true
    });
    if changed == Some(true) {
        state::render();
    }
    let mut corner = POINT::default();
    // SAFETY: `item.hwnd` là nút con Windows đang vẽ.
    unsafe {
        let _ = MapWindowPoints(item.hwnd, hwnd, &mut corner, 1);
    }
    state::copy(item.hdc, corner.x, corner.y, &item.rect);
}

fn command(w: usize) {
    const CLICKED: usize = 0;
    const DOUBLE_CLICKED: usize = 5;
    const BUTTON_FOCUSED: usize = 6;
    const EDIT_FOCUSED: usize = 0x100;
    const IDOK: u16 = 1;
    const IDCANCEL: u16 = 2;
    let (id, code) = ((w & 0xFFFF) as u16, w >> 16 & 0xFFFF);
    match (id, code) {
        (IDOK, CLICKED) => actions::enter(),
        (IDCANCEL, CLICKED) => {
            let _ = post(window(), WM_CLOSE, 0);
        }
        (_, CLICKED | DOUBLE_CLICKED) => actions::run(id),
        (_, BUTTON_FOCUSED | EDIT_FOCUSED) => actions::focused(id),
        _ => {}
    }
}

fn dpi_changed(l: isize) {
    if l == 0 {
        return;
    }
    // SAFETY: lParam của WM_DPICHANGED là RECT Windows đề nghị, còn sống trong lời gọi này.
    let suggested = unsafe { *(l as *const RECT) };
    let hwnd = window();
    let scale = system::scale_of(hwnd);
    // Giữ bộ phông cũ sống cho tới sau khi `fit()` và `relayout()` gắn phông mới (WM_SETFONT)
    // cho mọi ô EDIT con, tránh Use-After-Free HFONT khi Windows vẽ lại cửa sổ con.
    let old_fonts = with(|st| st.set_scale(scale));
    set_icons(hwnd);
    fit(Some((suggested.left, suggested.top)));
    state::relayout();
    drop(old_fonts);
}

fn activated(on: bool) {
    with(|st| st.active = on);
    if on {
        actions::reload();
        let id = with(|st| (st.focus, st.page.id()));
        if let Some((id, nav)) = id {
            focus(if state::child(id).is_some() { id } else { nav });
        }
    } else {
        state::render();
    }
}

fn timer(id: usize) {
    match id {
        state::FRAME_TIMER => state::frame(),
        state::HOVER_TIMER => track_mouse(),
        state::TOAST_TIMER => {
            // SAFETY: đồng hồ của chính cửa sổ này.
            unsafe {
                let _ = KillTimer(window(), id);
            }
            with(|st| st.toast = None);
            state::render();
        }
        _ => {}
    }
}

fn closed(hwnd: Handle) {
    WINDOW.store(0, Ordering::Release);
    // SAFETY: gỡ biểu tượng khỏi cửa sổ trước khi hủy; cuối cùng trả bộ nhớ vẽ lại cho Windows,
    // vì EnVi còn chạy ngầm rất lâu sau khi đóng Cài đặt.
    unsafe {
        for kind in [0, 1] {
            let old = SendMessageW(hwnd, WM_SETICON, kind, 0);
            if old != 0 {
                let _ = DestroyIcon(old as Handle);
            }
        }
        state::stop();
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

/// Trả về `None` để Windows xử lý theo cách mặc định.
fn handle(hwnd: Handle, message: u32, w: usize, l: isize) -> Option<isize> {
    let scale = || with(|st| st.scale).unwrap_or(1.0);
    let x = f32::from(l as u16 as i16);
    let y = f32::from((l >> 16) as u16 as i16);
    match message {
        WM_PAINT => paint_window(hwnd),
        WM_ERASEBKGND => return Some(1),
        WM_DRAWITEM if l != 0 => {
            // SAFETY: lParam của WM_DRAWITEM là DRAWITEMSTRUCT còn sống trong lời gọi này.
            paint_child(hwnd, unsafe { &*(l as *const DRAWITEMSTRUCT) });
            return Some(1);
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => return Some(state::color_field(w as Handle)),
        WM_COMMAND => command(w),
        WM_TIMER => timer(w),
        WM_SETCURSOR => {
            track_mouse();
            return None;
        }
        WM_MOUSEMOVE => {
            if with(|st| st.drag.is_some()) == Some(true) {
                drag_scroll_bar(y / scale());
            } else {
                track_mouse();
            }
        }
        WM_LBUTTONDOWN => grab_scroll_bar(x / scale(), y / scale()),
        WM_LBUTTONUP => {
            // SAFETY: nhả chuột đang giữ (nếu có).
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        WM_CAPTURECHANGED => {
            with(|st| st.drag = None);
        }
        WM_MOUSEWHEEL => wheel(w),
        WM_ACTIVATE => activated(w & 0xFFFF != 0),
        WM_SETFOCUS => {
            if let Some(id) = with(|st| st.focus) {
                focus(id);
            }
        }
        WM_DPICHANGED => dpi_changed(l),
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
            state::allow_motion();
            actions::refresh_looks();
            state::relayout();
            return None;
        }
        WM_ENABLED => {
            with(|st| {
                let cfg = st.view.cfg.clone();
                st.adopt(cfg);
            });
            state::relayout();
        }
        WM_STATUS => {
            let text = STATUS.lock().map(|s| s.clone()).unwrap_or_default();
            actions::toast(&text);
        }
        WM_STARTUP => actions::startup_answered(w != 0, l != 0),
        WM_CLOSE => {
            // SAFETY: cửa sổ của luồng này. Không lưu gì ở đây: mọi thay đổi đã lưu ngay khi bấm.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        WM_DESTROY => closed(hwnd),
        _ => return None,
    }
    Some(0)
}

unsafe extern "system" fn window_proc(hwnd: Handle, message: u32, w: usize, l: isize) -> isize {
    // Lỗi lập trình không được phép văng qua ranh giới Win32.
    let handled = catch_unwind(AssertUnwindSafe(|| handle(hwnd, message, w, l)));
    match handled {
        Ok(Some(result)) => result,
        // SAFETY: chuyển nguyên các tham số Windows đưa vào.
        _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}
