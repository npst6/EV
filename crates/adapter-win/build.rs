// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Nhúng `packaging/windows/EnVi.exe.manifest` và `packaging/windows/EnVi.ico` trực tiếp vào
//! PE resource của `EnVi.exe` (0 crate ngoài, 0 cần `rc.exe`), giúp `EnVi.exe` trở thành tệp đơn
//! tất cả trong 1 (tự mang biểu tượng Explorer/Taskbar, Common Controls v6 và PerMonitorV2 DPI).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn push_res_entry(out: &mut Vec<u8>, res_type: u16, res_id: u16, data: &[u8]) {
    let data_size = data.len() as u32;
    let header_size: u32 = 32;
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    // Type = numeric ID (0xFFFF, res_type)
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    // Name = numeric ID (0xFFFF, res_id)
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    // DataVersion (4), MemoryFlags (2 = MOVEABLE|PURE|DISCARDABLE 0x1030), LanguageId (2 = 0x0409), Version (4), Characteristics (4)
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0x1030u16.to_le_bytes());
    out.extend_from_slice(&0x0409u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

/// Chuyển tệp `.ico` sang tệp Win32 `.res` 32-bit chứa `RT_ICON` (type 3) và `RT_GROUP_ICON` (type 14, ID 1).
fn build_icon_res(ico: &[u8]) -> Option<Vec<u8>> {
    if ico.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let img_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || img_type != 1 || count == 0 || ico.len() < 6 + count * 16 {
        return None;
    }
    let mut res = Vec::with_capacity(ico.len() + 512);
    // 32-byte Win32 RES empty header
    res.extend_from_slice(&[
        0, 0, 0, 0, 0x20, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0,
    ]);
    let mut group = Vec::with_capacity(6 + count * 14);
    group.extend_from_slice(&ico[0..6]);
    for i in 0..count {
        let off = 6 + i * 16;
        let entry = &ico[off..off + 16];
        let bytes_in_res = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let img_offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let img_end = img_offset.checked_add(bytes_in_res)?;
        let img_data = ico.get(img_offset..img_end)?;
        let icon_id = (i + 1) as u16;
        push_res_entry(&mut res, 3, icon_id, img_data);
        // GRPICONDIRENTRY = 12 byte đầu của ICONDIRENTRY + 2 byte nID
        group.extend_from_slice(&entry[0..12]);
        group.extend_from_slice(&icon_id.to_le_bytes());
    }
    push_res_entry(&mut res, 14, 1, &group);
    Some(res)
}

fn embed_windows_icon(pkg_win_dir: &Path, target_env: &str) {
    let ico_path = pkg_win_dir.join("EnVi.ico");
    let Ok(ico_bytes) = fs::read(&ico_path) else {
        return;
    };
    let Some(res_bytes) = build_icon_res(&ico_bytes) else {
        return;
    };
    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let out_dir = PathBuf::from(out_dir);
    let res_path = out_dir.join("envi_icon.res");
    if fs::write(&res_path, &res_bytes).is_err() {
        return;
    }
    if target_env == "msvc" {
        if let Some(p) = res_path.to_str() {
            println!("cargo:rustc-link-arg-bin=EnVi={p}");
        }
        return;
    }
    // Trên toolchain GNU/LLVM-MinGW, chuyển `.res` sang `.o` bằng `windres` / `llvm-windres` nếu có.
    let obj_path = out_dir.join("envi_icon.o");
    for tool in ["llvm-windres", "windres", "x86_64-w64-mingw32-windres"] {
        let ok = std::process::Command::new(tool)
            .arg("-i")
            .arg(&res_path)
            .arg("-o")
            .arg(&obj_path)
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            if let Some(p) = obj_path.to_str() {
                println!("cargo:rustc-link-arg-bin=EnVi={p}");
            }
            return;
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/windows/EnVi.exe.manifest");
    println!("cargo:rerun-if-changed=../../packaging/windows/EnVi.ico");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" {
        if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
            let pkg_win = PathBuf::from(manifest_dir)
                .join("..")
                .join("..")
                .join("packaging")
                .join("windows");
            if target_env == "msvc" {
                let manifest = pkg_win.join("EnVi.exe.manifest");
                if let Some(path_str) = manifest.to_str() {
                    println!("cargo:rustc-link-arg-bin=EnVi=/MANIFEST:EMBED");
                    println!("cargo:rustc-link-arg-bin=EnVi=/MANIFESTINPUT:{path_str}");
                }
            }
            embed_windows_icon(&pkg_win, &target_env);
        }
    }
}
