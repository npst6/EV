// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Gõ tắt, danh sách ứng dụng và tên máy từ xa nằm trên đĩa ở dạng mã hóa, giống bản Mac.
//! Khóa là của Windows (DPAPI), gắn với tài khoản đăng nhập nên không bao giờ hiện hộp thoại.

use envi_runtime::{
    load_config_with_backup, parse_config_json, save_config_atomic, serialize_config,
    EnViRuntimeConfig,
};
use std::path::Path;

/// Biến đổi có thể thất bại: khóa của tài khoản khác, hồ sơ người dùng hỏng.
type Cipher = fn(&[u8]) -> Option<Vec<u8>>;

pub fn load(path: &Path) -> EnViRuntimeConfig {
    unseal(load_config_with_backup(path), dpapi::unprotect)
}

pub fn save(path: &Path, cfg: &EnViRuntimeConfig) -> std::io::Result<()> {
    // Chống symlink/reparse-point hijacking trước khi ghi cấu hình nhạy cảm.
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "refusing to overwrite symlink config file",
            ));
        }
    }
    save_config_atomic(path, &seal(cfg, dpapi::protect))
}

/// Tệp của bản cũ để chữ thường: mã hóa ngay khi mở app. Ghi hai lần để bản sao lưu cũng hết chữ thường.
pub fn seal_old_file(path: &Path) {
    if has_private(&load_config_with_backup(path)) {
        let cfg = load(path);
        let _ = save(path, &cfg).and_then(|()| save(path, &cfg));
    }
}

fn has_private(cfg: &EnViRuntimeConfig) -> bool {
    !(cfg.macros.is_empty() && cfg.bypass_apps.is_empty() && cfg.remote_hosts.is_empty())
}

fn seal(cfg: &EnViRuntimeConfig, protect: Cipher) -> EnViRuntimeConfig {
    let mut out = cfg.clone();
    // Còn phần chưa mở được thì giữ nguyên nó; mục mới thêm để chữ thường còn hơn mất cái nào.
    if !cfg.sealed.is_empty() || !has_private(cfg) {
        return out;
    }
    let private = EnViRuntimeConfig {
        macros: cfg.macros.clone(),
        bypass_apps: cfg.bypass_apps.clone(),
        remote_hosts: cfg.remote_hosts.clone(),
        ..EnViRuntimeConfig::default()
    };
    let mut plain_bytes = serialize_config(&private, None).into_bytes();
    let sealed = protect(&plain_bytes);
    plain_bytes.fill(0);
    if let Some(bytes) = sealed {
        out.sealed = bytes.iter().map(|b| format!("{b:02x}")).collect();
        out.macros.clear();
        out.bypass_apps.clear();
        out.remote_hosts.clear();
    }
    out
}

fn unseal(mut cfg: EnViRuntimeConfig, unprotect: Cipher) -> EnViRuntimeConfig {
    let mut raw = match from_hex(&cfg.sealed).and_then(|bytes| unprotect(&bytes)) {
        Some(b) => b,
        None => return cfg,
    };
    let parsed = std::str::from_utf8(&raw).ok().map(parse_config_json);
    raw.fill(0);
    let Some(private) = parsed else {
        return cfg;
    };
    for (key, value) in private.macros {
        cfg.macros.entry(key).or_insert(value);
    }
    for (mine, theirs) in [
        (&mut cfg.bypass_apps, private.bypass_apps),
        (&mut cfg.remote_hosts, private.remote_hosts),
    ] {
        for item in theirs {
            if !mine.contains(&item) {
                mine.push(item);
            }
        }
    }
    cfg.sealed.clear();
    cfg
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

#[cfg(not(target_os = "windows"))]
mod dpapi {
    pub fn protect(_: &[u8]) -> Option<Vec<u8>> {
        None
    }
    pub fn unprotect(_: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod dpapi {
    use std::ffi::c_void;
    use std::ptr;

    /// Không bao giờ hiện hộp thoại.
    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }

    type Transform = unsafe extern "system" fn(
        *const Blob,
        *const c_void,
        *const Blob,
        *const c_void,
        *const c_void,
        u32,
        *mut Blob,
    ) -> i32;

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            input: *const Blob,
            description: *const c_void,
            entropy: *const Blob,
            reserved: *const c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            input: *const Blob,
            description: *const c_void,
            entropy: *const Blob,
            reserved: *const c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }

    pub fn protect(bytes: &[u8]) -> Option<Vec<u8>> {
        run(CryptProtectData, bytes)
    }

    pub fn unprotect(bytes: &[u8]) -> Option<Vec<u8>> {
        run(CryptUnprotectData, bytes)
    }

    fn run(transform: Transform, bytes: &[u8]) -> Option<Vec<u8>> {
        let input = Blob {
            len: u32::try_from(bytes.len()).ok()?,
            data: bytes.as_ptr().cast_mut(),
        };
        let mut output = Blob {
            len: 0,
            data: ptr::null_mut(),
        };
        // SAFETY: `input` trỏ vào `bytes` còn sống suốt lời gọi và hàm chỉ đọc nó. Khi thành công, `output`
        // là vùng nhớ `len` byte do Windows cấp, được chép ra rồi trả lại đúng một lần bằng `LocalFree`.
        unsafe {
            let ok = transform(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            );
            if ok == 0 || output.data.is_null() {
                return None;
            }
            let copy = std::slice::from_raw_parts(output.data, output.len as usize).to_vec();
            let _ = LocalFree(output.data.cast());
            Some(copy)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flip(bytes: &[u8]) -> Option<Vec<u8>> {
        Some(bytes.iter().map(|b| b ^ 0x5A).collect())
    }
    fn refuse(_: &[u8]) -> Option<Vec<u8>> {
        None
    }
    fn sample() -> EnViRuntimeConfig {
        EnViRuntimeConfig {
            macros: [("dc".to_owned(), "Số 1\nHà Nội".to_owned())].into(),
            bypass_apps: vec!["code.exe".to_owned()],
            ..EnViRuntimeConfig::default()
        }
    }

    #[test]
    fn private_part_is_hidden_on_disk_and_comes_back_whole() {
        let on_disk = serialize_config(&seal(&sample(), flip), None);
        assert!(!on_disk.contains("Hà Nội") && !on_disk.contains("code.exe"));
        assert_eq!(unseal(parse_config_json(&on_disk), flip), sample());
    }

    #[test]
    fn unreadable_part_is_kept_and_new_entries_are_not_lost() {
        let sealed = seal(&sample(), flip);
        let mut locked = unseal(sealed.clone(), refuse);
        assert_eq!(locked.sealed, sealed.sealed);
        locked.macros.insert("moi".to_owned(), "Từ mới".to_owned());
        let back = unseal(seal(&locked, flip), flip);
        assert_eq!(back.macros.len(), 2);
        assert_eq!(back.sealed, "");
    }

    #[test]
    fn no_key_keeps_plain_text_and_garbage_is_ignored() {
        assert_eq!(seal(&sample(), refuse), sample());
        for junk in ["abc", "zz", "ếế"] {
            let mut cfg = sample();
            cfg.sealed = junk.to_owned();
            assert_eq!(unseal(cfg.clone(), flip), cfg);
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_key_round_trips() {
        let cfg = seal(&sample(), dpapi::protect);
        assert!(!cfg.sealed.is_empty());
        assert_eq!(unseal(cfg, dpapi::unprotect), sample());
    }
}
