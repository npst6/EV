// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Tự khởi động cùng Windows. Bộ cài tạo tác vụ `EnVi-AutoStart` chạy quyền quản trị (gõ được trong app
//! quyền cao, không hiện hộp thoại), nên ở đây chỉ bật / tắt nó; bản chạy rời thì dùng khóa `Run`.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const TASK: &str = "EnVi-AutoStart";
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "EnVi";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Gọi bằng đường dẫn đầy đủ để không chạy nhầm tệp cùng tên nằm cạnh app.
fn run(tool: &str, args: &[&str]) -> Option<String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    let out = Command::new(PathBuf::from(root).join("System32").join(tool))
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    out.status
        .success()
        // Có bản Windows in XML dạng UTF-16: bỏ byte 0 thì phần ASCII vẫn đọc được.
        .then(|| String::from_utf8_lossy(&out.stdout).replace('\0', ""))
}

/// `None`: chưa có tác vụ nào.
fn task_enabled() -> Option<bool> {
    let xml = run("schtasks.exe", &["/query", "/tn", TASK, "/xml"])?;
    Some(!xml.contains("<Enabled>false</Enabled>"))
}

/// Mất vài chục mili giây: gọi ở luồng nền.
pub fn is_on() -> bool {
    task_enabled() == Some(true) || run("reg.exe", &["query", RUN_KEY, "/v", RUN_NAME]).is_some()
}

/// Trả về trạng thái thật sau khi đổi: tác vụ do quản trị viên tạo nên EnVi quyền thường không tắt được.
pub fn set(on: bool) -> bool {
    let task = task_enabled();
    if task.is_some() && task != Some(on) {
        let flag = if on { "/enable" } else { "/disable" };
        let _ = run("schtasks.exe", &["/change", "/tn", TASK, flag]);
    }
    if on {
        if task_enabled() != Some(true) {
            if let Some(exe) = std::env::current_exe()
                .ok()
                .as_deref()
                .and_then(|p| p.to_str())
            {
                let value = format!("\"{exe}\"");
                let args = [
                    "add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &value, "/f",
                ];
                let _ = run("reg.exe", &args);
            }
        }
    } else {
        let _ = run("reg.exe", &["delete", RUN_KEY, "/v", RUN_NAME, "/f"]);
    }
    is_on()
}

pub fn set_in_background(on: bool) {
    let _ = std::thread::Builder::new()
        .name("envi-startup".to_owned())
        .spawn(move || set(on));
}
