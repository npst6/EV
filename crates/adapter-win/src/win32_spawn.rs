// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Chạy tiến trình phụ từ `EnVi.exe` sau khi đã `FreeConsole()`.

use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

/// Không tạo cửa sổ console: `EnVi.exe` là chương trình console nên con của nó sẽ nháy cửa sổ đen.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Lệnh chạy tiến trình phụ (giải nén bản cập nhật, mở lại chính EnVi). Phải đặt đủ ba tay cầm chuẩn:
/// sau `FreeConsole()` chúng đã hỏng, để thừa hưởng thì không tạo được tiến trình (26/12/2026).
pub fn quiet_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    command
}
