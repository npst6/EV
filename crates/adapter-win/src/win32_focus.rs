// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Xem ô đang nhận phím: có phải ô mật khẩu, có nằm trong trang đang điều khiển máy khác không.
//! Ô Win32 tự biết được; phần này lo trình duyệt, WPF, UWP, Electron.
//!
//! Hỏi UI Automation trên luồng riêng vì app đích có thể treo; hook phím chỉ đọc một cờ.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use crate::win_os::BrowserSuggestionField;

static PASSWORD: AtomicBool = AtomicBool::new(false);
static WATCH_PAGE: AtomicBool = AtomicBool::new(false);
/// Cửa sổ đã xem (32 bit cao) và kết quả (3 bit thấp). Cửa sổ khác thì kết quả không còn giá trị.
static PAGE: AtomicU64 = AtomicU64::new(0);
/// Đoạn chữ ngắn ngay trước con trỏ (kèm mã cửa sổ) để hỗ trợ click vào giữa từ cũ rồi sửa dấu.
/// Tuyệt đối không lưu khi ô đang chọn là ô mật khẩu; tự xóa ngay sau một lần đọc.
static CARET_BEFORE: Mutex<(u64, String)> = Mutex::new((0, String::new()));
const PAGE_MASK: u64 = 7;
const PAGE_LOCAL: u64 = 1;
const PAGE_REMOTE: u64 = 2;
/// Thanh địa chỉ trình duyệt (`CONTROL_EDIT` không nằm trong `CONTROL_DOCUMENT`).
const PAGE_ADDRESS_BAR: u64 = 3;
/// Ô nhập / gợi ý trong trang web (`CONTROL_EDIT`/`CONTROL_COMBOBOX` nằm trong `CONTROL_DOCUMENT`).
const PAGE_WEB_INPUT: u64 = 4;
/// Ô nhập / gợi ý trong trang web đang có phần chữ bôi đen (gợi ý tự điền).
const PAGE_WEB_INPUT_SELECTED: u64 = 5;
const PROBE_FAST_SELECTION: u8 = 1;
const PROBE_FULL: u8 = 2;
static PENDING_PROBE: AtomicU8 = AtomicU8::new(0);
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
const GET_CONTROL_VIEW_WALKER: usize = 14;
const WALKER_GET_PARENT: usize = 3;
const GET_CURRENT_PROPERTY: usize = 10;
const GET_CURRENT_PATTERN: usize = 16;
const GET_CURRENT_CONTROL_TYPE: usize = 21;
const GET_CURRENT_IS_PASSWORD: usize = 35;

// Vtable slots của IUIAutomationTextPattern / TextRangeArray / TextRange (UIAutomationClient.h).
const PATTERN_TEXT: i32 = 10_014;
const TEXT_GET_SELECTION: usize = 5;
const RANGE_ARRAY_GET_LENGTH: usize = 3;
const RANGE_ARRAY_GET_ELEMENT: usize = 4;
const RANGE_GET_TEXT: usize = 12;
const RANGE_MOVE_ENDPOINT_BY_UNIT: usize = 14;
const ENDPOINT_START: i32 = 0;
const TEXT_UNIT_CHARACTER: i32 = 0;

const PROPERTY_VALUE: i32 = 30_045;
const CONTROL_COMBOBOX: i32 = 50_003;
const CONTROL_EDIT: i32 = 50_004;
const CONTROL_DOCUMENT: i32 = 50_030;
const VT_BSTR: u16 = 8;
const MAX_PARENTS: usize = 64;

#[repr(C)]
struct Variant {
    kind: u16,
    reserved: [u16; 3],
    value: *const u16,
    extra: *const c_void,
}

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

#[link(name = "oleaut32")]
extern "system" {
    fn SysStringLen(text: *const u16) -> u32;
    fn SysFreeString(text: *const u16);
    fn VariantClear(value: *mut Variant) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
}

type Release = unsafe extern "system" fn(*mut c_void) -> u32;
type GetElement = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
type GetInt = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
type GetParent = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> i32;
type GetProperty = unsafe extern "system" fn(*mut c_void, i32, *mut Variant) -> i32;
type GetPattern = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
type GetRangeElement = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
type GetRangeText = unsafe extern "system" fn(*mut c_void, i32, *mut *const u16) -> i32;
type MoveEndpoint = unsafe extern "system" fn(*mut c_void, i32, i32, i32, *mut i32) -> i32;

/// Ô đang nhận phím là ô mật khẩu.
pub(crate) fn is_password() -> bool {
    PASSWORD.load(Ordering::Relaxed)
}

/// App trước mặt là trình duyệt thì mới xem địa chỉ trang.
pub(crate) fn watch_page(browser: bool) {
    WATCH_PAGE.store(browser, Ordering::Relaxed);
}

/// Con trỏ đang ở trong trang điều khiển máy khác? `None` là chưa biết, không phải "không".
pub(crate) fn page_is_remote(window: usize) -> Option<bool> {
    let page = PAGE.load(Ordering::Relaxed);
    (page != 0 && page >> 32 == window as u64 & 0xffff_ffff)
        .then_some(page & PAGE_MASK == PAGE_REMOTE)
}

/// Phân loại ô đang gõ trong trình duyệt để quyết định có dọn gợi ý bôi đen trước khi xóa lùi.
pub(crate) fn browser_suggestion_field(window: usize) -> BrowserSuggestionField {
    let page = PAGE.load(Ordering::Relaxed);
    if page == 0 || page >> 32 != window as u64 & 0xffff_ffff {
        return BrowserSuggestionField::Unknown;
    }
    match page & PAGE_MASK {
        PAGE_ADDRESS_BAR => BrowserSuggestionField::AddressBar,
        PAGE_WEB_INPUT => BrowserSuggestionField::WebInput {
            has_selection: false,
        },
        PAGE_WEB_INPUT_SELECTED => BrowserSuggestionField::WebInput {
            has_selection: true,
        },
        _ => BrowserSuggestionField::WebDocument,
    }
}

/// Xóa cờ bôi đen gợi ý trong trang ngay sau khi đã chèn cặp hủy gợi ý.
pub(crate) fn clear_web_selection(window: usize) {
    let target = window as u64 & 0xffff_ffff;
    let prev = PAGE.load(Ordering::Relaxed);
    if prev >> 32 == target && (prev & PAGE_MASK) == PAGE_WEB_INPUT_SELECTED {
        let _ = PAGE.compare_exchange(
            prev,
            target << 32 | PAGE_WEB_INPUT,
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }
}

/// Lấy (và xóa ngay khỏi bộ đệm) đoạn chữ đứng trước con trỏ của đúng cửa sổ `window`.
pub(crate) fn take_caret_text(window: usize) -> Option<String> {
    let mut guard = CARET_BEFORE.lock().ok()?;
    let target = window as u64 & 0xffff_ffff;
    if guard.0 != target || guard.1.is_empty() {
        return None;
    }
    guard.0 = 0;
    Some(std::mem::take(&mut guard.1))
}

/// Xóa ngay đoạn chữ trước con trỏ khi người dùng bấm phím điều hướng, `Ctrl+*` hoặc đổi cửa sổ.
pub(crate) fn clear_caret_text() {
    if let Ok(mut guard) = CARET_BEFORE.lock() {
        guard.0 = 0;
        guard.1.clear();
    }
}

/// Nhờ luồng nền xem lại toàn bộ ô đang nhận phím. Không chờ; nhiều lần gọi dồn dập gộp làm một.
pub(crate) fn check_again() {
    PENDING_PROBE.fetch_or(PROBE_FULL, Ordering::AcqRel);
    if let Some(requests) = REQUESTS.get() {
        let _ = requests.try_send(());
    }
}

/// Sau khi gõ phím trong trình duyệt, kiểm nhanh vùng bôi đen gợi ý (~8 ms) để kịp trước phím kế.
pub(crate) fn check_web_selection_fast() {
    PENDING_PROBE.fetch_or(PROBE_FAST_SELECTION, Ordering::AcqRel);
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
            // SAFETY: giữ ưu tiên NORMAL (vẫn dưới luồng hook TIME_CRITICAL) để UIA đọc vùng
            // bôi đen gợi ý kịp trước phím kế trên trình duyệt bận; khởi tạo COM riêng cho luồng này.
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
                let mut mask = PENDING_PROBE.swap(0, Ordering::AcqRel);
                loop {
                    if mask & PROBE_FAST_SELECTION != 0 && mask & PROBE_FULL == 0 {
                        // Kiểm 3 nhịp ngắn (4 ms, 12 ms, 22 ms; dừng ngay khi thấy bôi đen) để kịp
                        // cả nhịp gõ nhanh lẫn độ trễ đồng bộ cây UIA đa tiến trình của Chrome/Edge.
                        let mut interrupted = false;
                        for wait in [4, 8, 10] {
                            match receiver.recv_timeout(Duration::from_millis(wait)) {
                                Ok(()) => {
                                    mask = PENDING_PROBE.swap(0, Ordering::AcqRel);
                                    if mask != 0 {
                                        interrupted = true;
                                        break;
                                    }
                                }
                                Err(_) => {
                                    // SAFETY: automation là IUIAutomation còn sống suốt luồng này.
                                    if unsafe { probe_web_selection_fast(automation) } {
                                        break;
                                    }
                                }
                            }
                        }
                        if interrupted {
                            continue;
                        }
                        break;
                    }
                    if mask & PROBE_FULL != 0 {
                        // Lúc click hay Tab tới nơi, con trỏ còn ở ô cũ; xem 2 nhịp (30 ms, 150 ms).
                        // Dùng recv_timeout thay sleep để phím gõ mới (PROBE_FAST_SELECTION) đánh thức
                        // ngay lập tức, không bị kẹt 150 ms khiến phím thứ hai (vd `dd`) trượt chọn.
                        let mut interrupted = false;
                        for wait in [30, 150] {
                            match receiver.recv_timeout(Duration::from_millis(wait)) {
                                Ok(()) => {
                                    mask = PENDING_PROBE.swap(0, Ordering::AcqRel);
                                    if mask != 0 {
                                        interrupted = true;
                                        break;
                                    }
                                }
                                Err(_) => {
                                    // SAFETY: automation là IUIAutomation còn sống suốt luồng này.
                                    unsafe { look_at_focus(automation) };
                                    // Nếu nhịp đầu (30 ms) đã xác định rõ trạng thái ô của cửa sổ hiện tại
                                    // thì dừng ngay, không ngủ thêm 150 ms tránh chặn `PROBE_FAST_SELECTION`.
                                    let win = unsafe { GetForegroundWindow() } as u64 & 0xffff_ffff;
                                    let cur = PAGE.load(Ordering::Relaxed);
                                    if wait == 30 && cur != 0 && cur >> 32 == win {
                                        break;
                                    }
                                }
                            }
                        }
                        if interrupted {
                            continue;
                        }
                        // Nếu vừa có yêu cầu mới trong lúc look_at_focus đang chạy thì xử lý nốt.
                        mask = PENDING_PROBE.swap(0, Ordering::AcqRel);
                        if mask != 0 {
                            continue;
                        }
                    }
                    break;
                }
            }
        });
}

/// # Safety
/// `object` là đối tượng COM còn sống và có ít nhất `slot + 1` hàm trong bảng.
unsafe fn method(object: *mut c_void, slot: usize) -> *const c_void {
    *(*object.cast::<*const *const c_void>()).add(slot)
}

/// Giữ một tham chiếu COM, tự trả lại khi xong.
struct Element(*mut c_void);

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: con trỏ khác rỗng và ta đang giữ đúng một tham chiếu.
        unsafe {
            let release: Release = std::mem::transmute(method(self.0, RELEASE));
            release(self.0);
        }
    }
}

impl Element {
    fn new(object: *mut c_void) -> Option<Self> {
        // Không dùng `then_some`: nó dựng `Self` cả khi con trỏ rỗng, rồi hủy và làm sập app (25/12).
        (!object.is_null()).then(|| Self(object))
    }

    /// # Safety
    /// `slot` là hàm trả về một số nguyên trong bảng `IUIAutomationElement`.
    unsafe fn int(&self, slot: usize) -> i32 {
        let mut value = 0;
        let get: GetInt = std::mem::transmute(method(self.0, slot));
        if get(self.0, &mut value) < 0 {
            return 0;
        }
        value
    }

    fn address(&self) -> Option<String> {
        let mut value = Variant {
            kind: 0,
            reserved: [0; 3],
            value: ptr::null(),
            extra: ptr::null(),
        };
        // SAFETY: `value` là VARIANT rỗng hợp lệ; BSTR chỉ đọc trong độ dài của nó, trước khi giải phóng.
        unsafe {
            let get: GetProperty = std::mem::transmute(method(self.0, GET_CURRENT_PROPERTY));
            let ok = get(self.0, PROPERTY_VALUE, &mut value) >= 0;
            let text = (ok && value.kind == VT_BSTR && !value.value.is_null()).then(|| {
                let len = SysStringLen(value.value) as usize;
                String::from_utf16_lossy(std::slice::from_raw_parts(value.value, len))
            });
            let _ = VariantClear(&mut value);
            text.filter(|t| !t.is_empty())
        }
    }
    /// Kiểm nhanh xem vùng chọn hiện tại có khác rỗng không (để bắt gợi ý tự điền đang bôi đen).
    ///
    /// # Safety
    /// `self.0` là `IUIAutomationElement` hợp lệ và KHÔNG phải ô mật khẩu.
    unsafe fn has_nonempty_selection(&self) -> bool {
        let mut pat_raw = ptr::null_mut();
        let get_pat: GetPattern = std::mem::transmute(method(self.0, GET_CURRENT_PATTERN));
        if get_pat(self.0, PATTERN_TEXT, &mut pat_raw) < 0 {
            return false;
        }
        let Some(pat) = Element::new(pat_raw) else {
            return false;
        };
        let mut arr_raw = ptr::null_mut();
        let get_sel: GetElement = std::mem::transmute(method(pat.0, TEXT_GET_SELECTION));
        if get_sel(pat.0, &mut arr_raw) < 0 {
            return false;
        }
        let Some(arr) = Element::new(arr_raw) else {
            return false;
        };
        let mut len = 0i32;
        let get_len: GetInt = std::mem::transmute(method(arr.0, RANGE_ARRAY_GET_LENGTH));
        if get_len(arr.0, &mut len) < 0 || len <= 0 {
            return false;
        }
        let mut range_raw = ptr::null_mut();
        let get_elem: GetRangeElement = std::mem::transmute(method(arr.0, RANGE_ARRAY_GET_ELEMENT));
        if get_elem(arr.0, 0, &mut range_raw) < 0 {
            return false;
        }
        let Some(range) = Element::new(range_raw) else {
            return false;
        };
        let get_text: GetRangeText = std::mem::transmute(method(range.0, RANGE_GET_TEXT));
        let mut sel_bstr: *const u16 = ptr::null();
        if get_text(range.0, 1, &mut sel_bstr) >= 0 && !sel_bstr.is_null() {
            let sel_len = SysStringLen(sel_bstr);
            SysFreeString(sel_bstr);
            return sel_len > 0;
        }
        false
    }

    /// Đọc trạng thái vùng chọn và tối đa 64 ký tự ngay trước con trỏ qua `IUIAutomationTextPattern`.
    /// Trả về `(has_selection, text_before_caret)`. Khi đang bôi đen thì không trả `text_before_caret`.
    ///
    /// # Safety
    /// `self.0` là `IUIAutomationElement` hợp lệ và KHÔNG phải ô mật khẩu.
    unsafe fn caret_state(&self) -> (bool, Option<String>) {
        let mut pat_raw = ptr::null_mut();
        let get_pat: GetPattern = std::mem::transmute(method(self.0, GET_CURRENT_PATTERN));
        if get_pat(self.0, PATTERN_TEXT, &mut pat_raw) < 0 {
            return (false, None);
        }
        let Some(pat) = Element::new(pat_raw) else {
            return (false, None);
        };
        let mut arr_raw = ptr::null_mut();
        let get_sel: GetElement = std::mem::transmute(method(pat.0, TEXT_GET_SELECTION));
        if get_sel(pat.0, &mut arr_raw) < 0 {
            return (false, None);
        }
        let Some(arr) = Element::new(arr_raw) else {
            return (false, None);
        };
        let mut len = 0i32;
        let get_len: GetInt = std::mem::transmute(method(arr.0, RANGE_ARRAY_GET_LENGTH));
        if get_len(arr.0, &mut len) < 0 || len <= 0 {
            return (false, None);
        }
        let mut range_raw = ptr::null_mut();
        let get_elem: GetRangeElement = std::mem::transmute(method(arr.0, RANGE_ARRAY_GET_ELEMENT));
        if get_elem(arr.0, 0, &mut range_raw) < 0 {
            return (false, None);
        }
        let Some(range) = Element::new(range_raw) else {
            return (false, None);
        };
        let get_text: GetRangeText = std::mem::transmute(method(range.0, RANGE_GET_TEXT));
        // Nếu người dùng đang bôi đen chữ (hoặc trang đang gợi ý tự điền) thì không nhớ từ cũ.
        let mut sel_bstr: *const u16 = ptr::null();
        if get_text(range.0, 1, &mut sel_bstr) >= 0 && !sel_bstr.is_null() {
            let sel_len = SysStringLen(sel_bstr);
            SysFreeString(sel_bstr);
            if sel_len > 0 {
                return (true, None);
            }
        }
        let move_ep: MoveEndpoint =
            std::mem::transmute(method(range.0, RANGE_MOVE_ENDPOINT_BY_UNIT));
        let mut moved = 0i32;
        if move_ep(
            range.0,
            ENDPOINT_START,
            TEXT_UNIT_CHARACTER,
            -64,
            &mut moved,
        ) < 0
            || moved == 0
        {
            return (false, None);
        }
        let mut bstr: *const u16 = ptr::null();
        if get_text(range.0, 128, &mut bstr) < 0 || bstr.is_null() {
            return (false, None);
        }
        let u16_len = SysStringLen(bstr) as usize;
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(bstr, u16_len));
        SysFreeString(bstr);
        (false, (!text.is_empty()).then_some(text))
    }
}

/// Kiểm nhanh vùng bôi đen của ô nhập trong trang web (không leo cây `MAX_PARENTS`).
/// Trả về `true` nếu đã phát hiện có vùng bôi đen (dừng sớm nhịp kiểm thứ hai).
///
/// # Safety
/// `automation` là một `IUIAutomation` còn sống.
unsafe fn probe_web_selection_fast(automation: *mut c_void) -> bool {
    if !WATCH_PAGE.load(Ordering::Relaxed) || PASSWORD.load(Ordering::Relaxed) {
        return true;
    }
    let window = GetForegroundWindow() as u64 & 0xffff_ffff;
    let prev = PAGE.load(Ordering::Relaxed);
    if prev == 0 || prev >> 32 != window {
        look_at_focus(automation);
        let cur = PAGE.load(Ordering::Relaxed);
        return cur >> 32 == window && (cur & PAGE_MASK) == PAGE_WEB_INPUT_SELECTED;
    }
    let kind = prev & PAGE_MASK;
    if kind == PAGE_REMOTE || kind == PAGE_ADDRESS_BAR {
        return true;
    }
    let mut raw = ptr::null_mut();
    let get_focused: GetElement = std::mem::transmute(method(automation, GET_FOCUSED_ELEMENT));
    let ok = get_focused(automation, &mut raw) >= 0;
    let Some(element) = Element::new(raw).filter(|_| ok) else {
        return false;
    };
    if element.int(GET_CURRENT_IS_PASSWORD) != 0 {
        if GetForegroundWindow() as u64 & 0xffff_ffff == window {
            PASSWORD.store(true, Ordering::Relaxed);
        }
        return true;
    }
    let ctrl_type = element.int(GET_CURRENT_CONTROL_TYPE);
    if !matches!(ctrl_type, CONTROL_EDIT | CONTROL_COMBOBOX) {
        if kind != PAGE_LOCAL && GetForegroundWindow() as u64 & 0xffff_ffff == window {
            PAGE.store(window << 32 | PAGE_LOCAL, Ordering::Relaxed);
        }
        return true;
    }
    let selected = element.has_nonempty_selection();
    let next = if selected {
        PAGE_WEB_INPUT_SELECTED
    } else {
        PAGE_WEB_INPUT
    };
    if GetForegroundWindow() as u64 & 0xffff_ffff == window {
        PAGE.store(window << 32 | next, Ordering::Relaxed);
    }
    selected
}

/// # Safety
/// `automation` là một `IUIAutomation` còn sống.
unsafe fn look_at_focus(automation: *mut c_void) {
    let window = GetForegroundWindow() as u64 & 0xffff_ffff;
    let mut raw = ptr::null_mut();
    let get_focused: GetElement = std::mem::transmute(method(automation, GET_FOCUSED_ELEMENT));
    let ok = get_focused(automation, &mut raw) >= 0;
    let Some(element) = Element::new(raw).filter(|_| ok) else {
        PASSWORD.store(false, Ordering::Relaxed);
        clear_caret_text();
        return;
    };
    let is_pw = element.int(GET_CURRENT_IS_PASSWORD) != 0;
    // Chỉ cập nhật cờ mật khẩu nếu cửa sổ vẫn đang đứng trước, tránh ghi đè chéo cửa sổ khi UIA chậm.
    if GetForegroundWindow() as u64 & 0xffff_ffff == window {
        PASSWORD.store(is_pw, Ordering::Relaxed);
    } else {
        return;
    }
    let has_selection = if is_pw {
        clear_caret_text();
        false
    } else {
        let (has_sel, before) = element.caret_state();
        if let Some(before) = before {
            if GetForegroundWindow() as u64 & 0xffff_ffff == window {
                if let Ok(mut guard) = CARET_BEFORE.lock() {
                    guard.0 = window;
                    guard.1 = before;
                }
            }
        } else {
            clear_caret_text();
        }
        has_sel
    };
    if !WATCH_PAGE.load(Ordering::Relaxed) {
        return;
    }
    let Some(state) = page_of(automation, element, has_selection) else {
        // Nếu trước đó đang ở thanh địa chỉ/ô gợi ý mà nay UIA không xác định được trang
        // (iframe/canvas/quá sâu), phải xóa trạng thái cũ để không bật nhầm trong Google Docs / Notion.
        let prev = PAGE.load(Ordering::Relaxed);
        if prev >> 32 == window
            && matches!(prev & PAGE_MASK, PAGE_ADDRESS_BAR | PAGE_WEB_INPUT_SELECTED)
        {
            PAGE.store(0, Ordering::Relaxed);
        }
        return;
    };
    if GetForegroundWindow() as u64 & 0xffff_ffff == window {
        PAGE.store(window << 32 | state, Ordering::Relaxed);
    }
}

/// Đi từ ô đang gõ lên các trang chứa nó (khung lồng nhau cũng là trang).
/// Trả về `PAGE_REMOTE`, `PAGE_ADDRESS_BAR`, `PAGE_WEB_INPUT(_SELECTED)` hoặc `PAGE_LOCAL`.
///
/// # Safety
/// `automation` là một `IUIAutomation` còn sống.
unsafe fn page_of(automation: *mut c_void, focused: Element, has_selection: bool) -> Option<u64> {
    let mut raw = ptr::null_mut();
    let get_walker: GetElement = std::mem::transmute(method(automation, GET_CONTROL_VIEW_WALKER));
    if get_walker(automation, &mut raw) < 0 {
        return None;
    }
    let walker = Element::new(raw)?;
    let get_parent: GetParent = std::mem::transmute(method(walker.0, WALKER_GET_PARENT));
    let ctrl_type = focused.int(GET_CURRENT_CONTROL_TYPE);
    // Thanh địa chỉ là `CONTROL_EDIT` và không nằm trong bất kỳ `CONTROL_DOCUMENT` nào.
    let is_edit = ctrl_type == CONTROL_EDIT;
    let is_web_input_ctrl = matches!(ctrl_type, CONTROL_EDIT | CONTROL_COMBOBOX);
    let mut saw_document = false;
    let mut local = is_edit;
    let mut element = focused;
    let mut reached_root = false;
    for _ in 0..MAX_PARENTS {
        if element.int(GET_CURRENT_CONTROL_TYPE) == CONTROL_DOCUMENT {
            saw_document = true;
            match element.address() {
                Some(url) if envi_runtime::url_is_remote_desktop(&url) => return Some(PAGE_REMOTE),
                Some(_) => local = true,
                None => return None,
            }
        }
        let mut parent = ptr::null_mut();
        if get_parent(walker.0, element.0, &mut parent) < 0 {
            return None;
        }
        match Element::new(parent) {
            Some(next) => element = next,
            None => {
                reached_root = true;
                break;
            }
        }
    }
    // Chạm trần MAX_PARENTS mà chưa tới gốc thì coi là "chưa biết" (None), không đè đoán theo tiêu đề.
    if !(reached_root && local) {
        return None;
    }
    Some(if is_edit && !saw_document {
        PAGE_ADDRESS_BAR
    } else if is_web_input_ctrl && saw_document {
        if has_selection {
            PAGE_WEB_INPUT_SELECTED
        } else {
            PAGE_WEB_INPUT
        }
    } else {
        PAGE_LOCAL
    })
}
