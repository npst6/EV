// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Giao diện dò hệ điều hành Windows (kiểm tra ô mật khẩu `ES_PASSWORD` qua `GetGUIThreadInfo`
//! và lấy `GetClipboardSequenceNumber`).

/// Quan hệ mức quyền (UIPI) giữa tiến trình `EnVi` và cửa sổ đang ở trước mặt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinElevationState {
    /// Cùng mức quyền (cho phép `SendInput` / TSF hoạt động bình thường).
    SameIntegrity,
    /// Cửa sổ đích chạy quyền cao hơn (Admin/UAC) trong khi hook chạy quyền thường.
    BlockedByUipi,
}

/// Giao diện trừu tượng dò OS giúp toàn bộ chính sách Windows kiểm thử đơn vị được trên mọi máy.
pub trait WinOsProbe: std::fmt::Debug {
    fn elevation_state(&self, foreground_hwnd: u64) -> WinElevationState;
    fn clipboard_sequence_number(&self) -> u32;
    fn is_password_control(&self, foreground_hwnd: u64, class_name: &str) -> bool;
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code, clippy::upper_case_acronyms)]
mod win_probe_ffi {
    use std::ffi::c_void;
    use std::mem::size_of;

    #[repr(C)]
    struct GUITHREADINFO {
        cb_size: u32,
        flags: u32,
        hwnd_active: *mut c_void,
        hwnd_focus: *mut c_void,
        hwnd_capture: *mut c_void,
        hwnd_menu_owner: *mut c_void,
        hwnd_move_size: *mut c_void,
        hwnd_caret: *mut c_void,
        rc_caret: [i32; 4],
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn GetClipboardSequenceNumber() -> u32;
        fn GetWindowLongW(hwnd: *mut c_void, index: i32) -> i32;
        fn GetClassNameW(hwnd: *mut c_void, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
        fn GetGUIThreadInfo(id_thread: u32, lpgui: *mut GUITHREADINFO) -> i32;
    }

    pub fn probe_focused_password_style(foreground_hwnd: u64) -> bool {
        if foreground_hwnd == 0 {
            return false;
        }
        const GWL_STYLE: i32 = -16;
        const ES_PASSWORD: i32 = 0x0020;
        // SAFETY: Hỏi ô con đang tập trung (`hwndFocus`) của luồng cửa sổ trước mặt và chỉ kiểm `ES_PASSWORD`
        // khi tên lớp điều khiển thật sự là `Edit` / `RichEdit`.
        unsafe {
            let mut pid: u32 = 0;
            let tid = GetWindowThreadProcessId(foreground_hwnd as usize as *mut c_void, &mut pid);
            let mut gti = GUITHREADINFO {
                cb_size: size_of::<GUITHREADINFO>() as u32,
                flags: 0,
                hwnd_active: std::ptr::null_mut(),
                hwnd_focus: std::ptr::null_mut(),
                hwnd_capture: std::ptr::null_mut(),
                hwnd_menu_owner: std::ptr::null_mut(),
                hwnd_move_size: std::ptr::null_mut(),
                hwnd_caret: std::ptr::null_mut(),
                rc_caret: [0; 4],
            };
            let target =
                if tid != 0 && GetGUIThreadInfo(tid, &mut gti) != 0 && !gti.hwnd_focus.is_null() {
                    gti.hwnd_focus
                } else {
                    return false;
                };
            let mut cls_buf = [0u16; 64];
            let cls_len = GetClassNameW(target, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
            if cls_len <= 0 {
                return false;
            }
            let cls = String::from_utf16_lossy(&cls_buf[..cls_len as usize]);
            if !super::is_edit_class(&cls) {
                return false;
            }
            let style = GetWindowLongW(target, GWL_STYLE);
            (style & ES_PASSWORD) != 0
        }
    }
}

/// Ô chữ có nhiều tên lớp: `Edit`, `RichEdit50W`, `WindowsForms10.EDIT.app…` (.NET), `TEdit` (Delphi).
#[cfg(any(target_os = "windows", test))]
fn is_edit_class(class_name: &str) -> bool {
    class_name.to_ascii_lowercase().contains("edit")
}

/// Bộ dò `user32.dll` thật trên Windows; trả về mặc định an toàn trên hệ điều hành khác.
#[derive(Debug, Default, Clone, Copy)]
pub struct WinHostStubProbe;

impl WinOsProbe for WinHostStubProbe {
    fn elevation_state(&self, _foreground_hwnd: u64) -> WinElevationState {
        // Không tự chặn gõ tiếng Việt bằng cách đoán qua `OpenProcess` (dễ lỗi trên Chrome sandbox,
        // Edge và ứng dụng bảo vệ của Windows 11 dù `SendInput` vẫn chạy tốt).
        WinElevationState::SameIntegrity
    }

    #[allow(unsafe_code)]
    fn clipboard_sequence_number(&self) -> u32 {
        #[cfg(target_os = "windows")]
        {
            // SAFETY: `GetClipboardSequenceNumber` là hàm Win32 không tác dụng phụ và an toàn đa luồng.
            unsafe { win_probe_ffi::GetClipboardSequenceNumber() }
        }
        #[cfg(not(target_os = "windows"))]
        {
            0
        }
    }

    fn is_password_control(&self, foreground_hwnd: u64, class_name: &str) -> bool {
        if class_name.eq_ignore_ascii_case("Credential Dialog Xaml Host") {
            return true;
        }
        #[cfg(target_os = "windows")]
        {
            win_probe_ffi::probe_focused_password_style(foreground_hwnd)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = foreground_hwnd;
            false
        }
    }
}

/// Loại ô đang gõ trong trình duyệt, dùng để quyết định có cần dọn gợi ý bôi đen trước khi xóa lùi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserSuggestionField {
    /// Chưa xác định được qua UIA.
    Unknown,
    /// Thanh địa chỉ (`CONTROL_EDIT` nằm ngoài `CONTROL_DOCUMENT`).
    AddressBar,
    /// Ô nhập / ô gợi ý nằm trong trang web (`CONTROL_EDIT` / `CONTROL_COMBOBOX`).
    /// Chỉ dọn khi thật sự có vùng chữ đang được bôi đen (`has_selection == true`).
    WebInput { has_selection: bool },
    /// Vùng soạn thảo trang (Google Docs, Notion, `contenteditable`...): không chèn khoảng trắng phụ.
    WebDocument,
}

/// Quyết định có chèn cặp hủy gợi ý trước chuỗi xóa lùi khi gõ trong trình duyệt không.
pub fn should_clear_browser_suggestion(
    is_browser: bool,
    is_remote: bool,
    backspaces: usize,
    field: BrowserSuggestionField,
    fix_autocomplete: bool,
) -> bool {
    if !is_browser || is_remote || backspaces == 0 {
        return false;
    }
    match field {
        BrowserSuggestionField::AddressBar => true,
        BrowserSuggestionField::WebInput { has_selection } => has_selection,
        BrowserSuggestionField::WebDocument => false,
        BrowserSuggestionField::Unknown => fix_autocomplete,
    }
}

/// Phím nằm trong hàng đợi quá 800 ms lúc hệ thống đơ cứng thì không chèn xóa lùi trễ (tránh lệch chữ).
/// Xử lý đúng quay vòng `GetTickCount()` sau 49,7 ngày và trường hợp đồng hồ phím chạy nhỉnh hơn `now` vài ms.
pub fn is_stale_key_event(now_tick_ms: u32, key_time_ms: u32) -> bool {
    if key_time_ms == 0 {
        return false;
    }
    let elapsed = now_tick_ms.wrapping_sub(key_time_ms);
    elapsed > 800 && elapsed < 0x8000_0000
}

/// Kiểm tra tên tiến trình có phải trình duyệt phổ biến trên Windows không.
pub fn is_browser_exe(proc_name: &str) -> bool {
    let lower = proc_name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "chrome.exe"
            | "msedge.exe"
            | "brave.exe"
            | "firefox.exe"
            | "opera.exe"
            | "vivaldi.exe"
            | "arc.exe"
            | "coccoc.exe"
    )
}

/// Trích trường `"tag_name"` từ phản hồi JSON GitHub Releases (0 phụ thuộc serde).
pub fn extract_release_tag(body: &str) -> String {
    let Some(pos) = body.find("\"tag_name\"") else {
        return String::new();
    };
    let rest = &body[pos + "\"tag_name\"".len()..];
    let Some(colon) = rest.find(':') else {
        return String::new();
    };
    let after_colon = rest[colon + 1..].trim_start();
    let Some(stripped) = after_colon.strip_prefix('"') else {
        return String::new();
    };
    let Some(end) = stripped.find('"') else {
        return String::new();
    };
    stripped[..end].trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::{
        extract_release_tag, is_browser_exe, is_edit_class, is_stale_key_event,
        should_clear_browser_suggestion, BrowserSuggestionField,
    };

    #[test]
    fn dotnet_and_delphi_text_boxes_are_edit_controls() {
        for class in [
            "Edit",
            "RichEdit50W",
            "WindowsForms10.EDIT.app.0.141b42a_r6_ad1",
            "TEdit",
        ] {
            assert!(is_edit_class(class), "{class}");
        }
        assert!(!is_edit_class("Chrome_RenderWidgetHostHWND"));
    }

    #[test]
    fn stale_key_guard_catches_freeze_and_handles_tick_wraparound() {
        assert!(!is_stale_key_event(10_000, 0));
        assert!(!is_stale_key_event(10_000, 10_000));
        assert!(!is_stale_key_event(10_800, 10_000));
        assert!(is_stale_key_event(10_801, 10_000));
        // Đồng hồ phím nhỉnh hơn `GetTickCount()` vài ms không được coi là quá hạn.
        assert!(!is_stale_key_event(10_000, 10_005));
        // Quay vòng `u32::MAX` sau 49,7 ngày.
        assert!(!is_stale_key_event(50, u32::MAX - 10));
        assert!(is_stale_key_event(900, u32::MAX - 10));
    }

    #[test]
    fn browser_detection_and_release_tag_parser_cover_edge_cases() {
        for exe in ["chrome.exe", "MSEDGE.EXE", "brave.exe", "CocCoc.exe"] {
            assert!(is_browser_exe(exe), "{exe}");
        }
        for exe in ["notepad.exe", "WINWORD.EXE", "Zalo.exe", ""] {
            assert!(!is_browser_exe(exe), "{exe}");
        }
        assert_eq!(
            extract_release_tag(r#"{"id":1,"tag_name": "v1.0.42", "draft":false}"#),
            "v1.0.42"
        );
        assert_eq!(extract_release_tag(r#"{"name":"no tag"}"#), "");
        assert_eq!(extract_release_tag(r#"{"tag_name": 123}"#), "");
    }

    #[test]
    fn web_input_with_selection_clears_suggestion_but_docs_never_do() {
        for fix_ac in [false, true] {
            assert!(should_clear_browser_suggestion(
                true,
                false,
                1,
                BrowserSuggestionField::AddressBar,
                fix_ac,
            ));
            assert!(
                should_clear_browser_suggestion(
                    true,
                    false,
                    1,
                    BrowserSuggestionField::WebInput {
                        has_selection: true
                    },
                    fix_ac,
                ),
                "ô gợi ý trong trang có bôi đen phải được dọn (fix_ac={fix_ac})"
            );
            assert!(
                !should_clear_browser_suggestion(
                    true,
                    false,
                    1,
                    BrowserSuggestionField::WebInput {
                        has_selection: false
                    },
                    fix_ac,
                ),
                "ô nhập trong trang không có bôi đen không được chèn khoảng trắng phụ"
            );
            assert!(
                !should_clear_browser_suggestion(
                    true,
                    false,
                    1,
                    BrowserSuggestionField::WebDocument,
                    fix_ac,
                ),
                "Google Docs / Notion tuyệt đối không được chèn khoảng trắng phụ"
            );
        }
        assert!(!should_clear_browser_suggestion(
            true,
            false,
            0,
            BrowserSuggestionField::WebInput {
                has_selection: true
            },
            true,
        ));
        assert!(!should_clear_browser_suggestion(
            true,
            true,
            1,
            BrowserSuggestionField::WebInput {
                has_selection: true
            },
            true,
        ));
    }
}
