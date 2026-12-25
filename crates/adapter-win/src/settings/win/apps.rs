// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Tên và biểu tượng thật của các app: app đang mở, hoặc app đã lưu trong danh sách.

use std::ffi::c_void;
use std::path::Path;
use std::ptr;

use super::ffi::*;

#[derive(Debug, Clone, Default)]
pub struct App {
    /// Tên tệp, đúng như phần gõ phím so sánh.
    pub exe: String,
    pub name: String,
    pub path: String,
}

/// Cửa sổ khung của Windows, không phải app người dùng gõ chữ.
const HIDDEN: [&str; 4] = [
    "applicationframehost.exe",
    "textinputhost.exe",
    "shellexperiencehost.exe",
    "systemsettings.exe",
];

unsafe extern "system" fn collect(hwnd: Handle, param: isize) -> i32 {
    const GW_OWNER: u32 = 4;
    // SAFETY: `param` là con trỏ tới Vec trong `running`, còn sống vì EnumWindows chạy đồng bộ.
    unsafe {
        let pids = &mut *(param as *mut Vec<u32>);
        let mut pid = 0;
        let _ = GetWindowThreadProcessId(hwnd, &mut pid);
        // Bỏ qua cửa sổ của chính EnVi trước: hỏi độ dài tiêu đề của nó là gửi thông điệp cho mình.
        if pid != 0
            && pid != std::process::id()
            && !pids.contains(&pid)
            && IsWindowVisible(hwnd) != 0
            && GetWindow(hwnd, GW_OWNER).is_null()
            && GetWindowTextLengthW(hwnd) > 0
        {
            pids.push(pid);
        }
    }
    1
}

fn path_of(pid: u32) -> Option<String> {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    // SAFETY: `len` báo đúng kích thước bộ đệm; handle đóng ngay sau khi dùng.
    let ok = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut len);
        let _ = CloseHandle(process);
        ok
    };
    (ok != 0).then(|| narrow(&buffer))
}

fn file_name(path: &str) -> String {
    let name = Path::new(path).file_name();
    name.map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// App đang có cửa sổ, xếp theo tên.
pub fn running() -> Vec<App> {
    let mut pids: Vec<u32> = Vec::new();
    // SAFETY: `pids` sống tới khi EnumWindows trả về.
    unsafe {
        let _ = EnumWindows(collect, &mut pids as *mut Vec<u32> as isize);
    }
    let mut apps: Vec<App> = Vec::new();
    for path in pids.into_iter().filter_map(path_of) {
        let exe = file_name(&path);
        let known = |a: &App| a.exe.eq_ignore_ascii_case(&exe);
        if exe.is_empty()
            || HIDDEN.iter().any(|h| h.eq_ignore_ascii_case(&exe))
            || apps.iter().any(known)
        {
            continue;
        }
        apps.push(App {
            name: display_name(&path, &exe),
            exe,
            path,
        });
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// App đã lưu: đang mở thì biết ngay đường dẫn, không thì tìm như hộp Run của Windows.
pub fn find(exe: &str, running: &[App]) -> App {
    if let Some(app) = running.iter().find(|a| a.exe.eq_ignore_ascii_case(exe)) {
        return app.clone();
    }
    let path = installed_path(exe).unwrap_or_default();
    App {
        exe: exe.to_owned(),
        name: display_name(&path, exe),
        path,
    }
}

fn installed_path(exe: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    // HKEY_CURRENT_USER trước, rồi HKEY_LOCAL_MACHINE.
    for root in [0x8000_0001u32, 0x8000_0002] {
        let key = wide(&format!(
            r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe}"
        ));
        let mut bytes = std::mem::size_of_val(&buffer) as u32;
        const RRF_RT_REG_SZ: u32 = 2;
        // SAFETY: `bytes` báo đúng kích thước bộ đệm; tên giá trị rỗng = giá trị mặc định.
        let status = unsafe {
            RegGetValueW(
                root as i32 as isize,
                key.as_ptr(),
                ptr::null(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        let path = narrow(&buffer).trim_matches('"').to_owned();
        if status == 0 && Path::new(&path).is_file() {
            return Some(path);
        }
    }
    let file = wide(exe);
    // SAFETY: độ dài truyền vào đúng bằng bộ đệm; đường dẫn rỗng = các thư mục mặc định.
    let len = unsafe {
        SearchPathW(
            ptr::null(),
            file.as_ptr(),
            ptr::null(),
            buffer.len() as u32,
            buffer.as_mut_ptr(),
            ptr::null_mut(),
        )
    } as usize;
    (len > 0 && len < buffer.len()).then(|| narrow(&buffer))
}

/// Tên app trong thông tin phiên bản của tệp exe; không có thì tên tệp bỏ đuôi.
fn display_name(path: &str, exe: &str) -> String {
    description(path).unwrap_or_else(|| {
        let stem = Path::new(exe).file_stem();
        stem.map_or_else(|| exe.to_owned(), |s| s.to_string_lossy().into_owned())
    })
}

fn description(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let file = wide(path);
    // SAFETY: khối dữ liệu dài đúng cỡ Windows báo và sống tới khi đọc xong; mọi con trỏ trả về
    // trỏ vào khối đó và được kiểm rỗng cùng độ dài.
    unsafe {
        let size = GetFileVersionInfoSizeW(file.as_ptr(), ptr::null_mut());
        if size == 0 {
            return None;
        }
        // Khối u32 để các con trỏ bên trong được căn hàng.
        let mut block = vec![0u32; size as usize / 4 + 1];
        if GetFileVersionInfoW(file.as_ptr(), 0, size, block.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let ask = |query: &str| -> Option<(*const u16, usize)> {
            let query = wide(query);
            let mut value: *mut c_void = ptr::null_mut();
            let mut len = 0u32;
            let ok = VerQueryValueW(block.as_ptr().cast(), query.as_ptr(), &mut value, &mut len);
            (ok != 0 && !value.is_null() && len > 0).then_some((value as *const u16, len as usize))
        };
        let (codes, bytes) = ask(r"\VarFileInfo\Translation")?;
        if bytes < 4 {
            return None;
        }
        let (language, page) = (*codes, *codes.add(1));
        let (text, len) = ask(&format!(
            r"\StringFileInfo\{language:04x}{page:04x}\FileDescription"
        ))?;
        let name = narrow(std::slice::from_raw_parts(text, len));
        let name = name.trim();
        (!name.is_empty()).then(|| name.to_owned())
    }
}

/// Biểu tượng nét đúng cỡ màn hình; không tìm thấy tệp thì biểu tượng app chung của Windows.
pub fn icon(path: &str, size: i32) -> Handle {
    let mut found: Handle = ptr::null_mut();
    let generic = wide("imageres.dll");
    let own = wide(path);
    // SAFETY: nhận đúng một handle vào `found`; nơi gọi hủy bằng DestroyIcon.
    unsafe {
        let mut extract = |file: &[u16], index: i32| {
            let _ = PrivateExtractIconsW(
                file.as_ptr(),
                index,
                size,
                size,
                &mut found,
                ptr::null_mut(),
                1,
                0,
            );
            !found.is_null()
        };
        if path.is_empty() || !extract(&own, 0) {
            // Số 11 trong imageres.dll là biểu tượng app mặc định.
            let _ = extract(&generic, 11);
        }
    }
    found
}
