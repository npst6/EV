// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Hồi quy 26/12/2026: bản portable tải xong gói cập nhật nhưng `tar.exe` không chạy được
//! ("The request is not supported", os error 50) vì `EnVi.exe` đã `FreeConsole()`, ba tay cầm
//! chuẩn còn lại đã hỏng mà tiến trình con vẫn thừa hưởng. Tệp này chỉ có một ca vì
//! `SetStdHandle` đổi trạng thái của cả tiến trình.
#![cfg(target_os = "windows")]
#![allow(unsafe_code)]

use std::ffi::c_void;

#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
    fn SetStdHandle(n_std_handle: u32, handle: *mut c_void) -> i32;
}

#[test]
fn helper_process_starts_when_std_handles_are_stale() {
    let ids = [-10_i32 as u32, -11_i32 as u32, -12_i32 as u32];
    // SAFETY: ba mã chuẩn hợp lệ; chỉ đọc tay cầm hiện tại để trả lại sau.
    let saved = ids.map(|id| unsafe { GetStdHandle(id) });
    for id in ids {
        // SAFETY: giá trị giả không bao giờ được giải tham chiếu, chỉ mô phỏng tay cầm đã đóng.
        let _ = unsafe { SetStdHandle(id, 0x0BAD_0000_usize as *mut c_void) };
    }
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    let tar = std::path::PathBuf::from(root)
        .join("System32")
        .join("tar.exe");
    let status = adapter_win::win32_spawn::quiet_command(tar)
        .arg("--version")
        .status();
    for (id, handle) in ids.into_iter().zip(saved) {
        // SAFETY: trả lại đúng tay cầm đã đọc ở trên.
        let _ = unsafe { SetStdHandle(id, handle) };
    }
    assert!(
        matches!(&status, Ok(s) if s.success()),
        "không chạy được tar.exe: {status:?}"
    );
}
