// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Embed `packaging/windows/VnKey.exe.manifest` into `VnKey.exe` on Windows MSVC builds so
//! Windows 10/11 loads Common Controls v6 (crisp Fluent buttons/comboboxes/checkboxes) and
//! PerMonitorV2 High-DPI scaling natively with zero external crates.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/windows/VnKey.exe.manifest");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
            let manifest = PathBuf::from(manifest_dir)
                .join("..")
                .join("..")
                .join("packaging")
                .join("windows")
                .join("VnKey.exe.manifest");
            if let Some(path_str) = manifest.to_str() {
                println!("cargo:rustc-link-arg-bin=VnKey=/MANIFEST:EMBED");
                println!("cargo:rustc-link-arg-bin=VnKey=/MANIFESTINPUT:{path_str}");
            }
        }
    }
}
