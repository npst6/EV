// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Nhận ô mật khẩu ở nơi không dùng ô Win32: trình duyệt, WPF, UWP, Electron.
//!
//! Hỏi UI Automation trên luồng riêng vì app đích có thể treo; hook phím chỉ đọc một cờ.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::OnceLock;
use std::time::Duration;

static FOCUSED: AtomicBool = AtomicBool::new(false);
static REQUESTS: OnceLock<SyncSender<()>> = OnceLock::new();

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

const CLSID_UI_AUTOMATION: Guid = Guid(
    0xff48_dba4,
    0x60ef,
    0x4201,
    [0xaa, 0x87, 0x54, 0x10, 0x3e, 0xef, 0x59, 0x4e],
);
const IID_UI_AUTOMATION: Guid = Guid(
    0x30cb_e57d,
    0xd9d0,
    0x452a,
    [0xab, 0x13, 0x7a, 0xc5, 0xac, 0x48, 0x25, 0xee],
);
// Thứ tự hàm trong bảng của COM (UIAutomationClient.h).
const RELEASE: usize = 2;
const GET_FOCUSED_ELEMENT: usize = 8;
const GET_CURRENT_IS_PASSWORD: usize = 35;

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, model: u32) -> i32;
    fn CoCreateInstance(
        class: *const Guid,
        outer: *mut c_void,
        context: u32,
        interface: *const Guid,
        out: *mut *mut c_void,
    ) -> i32;
}

type Release = unsafe extern "system" fn(*mut c_void) -> u32;
type GetElement = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type GetBool = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;

/// Ô đang nhận phím là ô mật khẩu.
pub(crate) fn focused() -> bool {
    FOCUSED.load(Ordering::Relaxed)
}

/// Nhờ luồng nền xem lại ô đang nhận phím. Không chờ; nhiều lần gọi dồn dập gộp làm một.
pub(crate) fn check_again() {
    if let Some(requests) = REQUESTS.get() {
        let _ = requests.try_send(());
    }
}

pub(crate) fn start() {
    let (sender, receiver) = sync_channel(1);
    if REQUESTS.set(sender).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("envi-password-watch".to_owned())
        .spawn(move || {
            let mut automation = ptr::null_mut();
            // SAFETY: khởi tạo COM cho riêng luồng này; con trỏ ra hợp lệ và được kiểm rỗng.
            unsafe {
                let _ = CoInitializeEx(ptr::null_mut(), 0);
                let _ = CoCreateInstance(
                    &CLSID_UI_AUTOMATION,
                    ptr::null_mut(),
                    1,
                    &IID_UI_AUTOMATION,
                    &mut automation,
                );
            }
            if automation.is_null() {
                return;
            }
            while receiver.recv().is_ok() {
                // Lúc click hay Tab tới nơi, con trỏ còn ở ô cũ; xem lần nữa vì trang web chuyển ô chậm.
                for wait in [30, 150] {
                    std::thread::sleep(Duration::from_millis(wait));
                    // SAFETY: automation là IUIAutomation còn sống suốt luồng này.
                    let password = unsafe { focused_is_password(automation) };
                    FOCUSED.store(password, Ordering::Relaxed);
                }
            }
        });
}

/// # Safety
/// `object` là đối tượng COM còn sống và có ít nhất `slot + 1` hàm trong bảng.
unsafe fn method(object: *mut c_void, slot: usize) -> *const c_void {
    *(*object.cast::<*const *const c_void>()).add(slot)
}

/// # Safety
/// `automation` là một `IUIAutomation` còn sống.
unsafe fn focused_is_password(automation: *mut c_void) -> bool {
    let mut element = ptr::null_mut();
    let get_focused: GetElement = std::mem::transmute(method(automation, GET_FOCUSED_ELEMENT));
    if get_focused(automation, &mut element) < 0 || element.is_null() {
        return false;
    }
    let mut password = 0;
    let is_password: GetBool = std::mem::transmute(method(element, GET_CURRENT_IS_PASSWORD));
    let ok = is_password(element, &mut password) >= 0;
    let release: Release = std::mem::transmute(method(element, RELEASE));
    release(element);
    ok && password != 0
}
