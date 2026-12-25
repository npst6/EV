// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Âm báo khi chuyển Việt – Anh. Tự tạo hai nốt vì bộ âm mặc định của Windows dùng chung một tiếng
//! cho hầu hết thông báo, nghe không biết vừa sang tiếng nào.

use std::ffi::c_void;
use std::ptr;

use crate::settings::tone::switch_tone;

/// Phát xong mới trả về, vì bộ nhớ âm thanh phải còn sống lúc phát.
const SND_SYNC: u32 = 0x0000;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const c_void, module: *mut c_void, flags: u32) -> i32;
}

/// Chạy ở luồng riêng: mở thiết bị âm thanh có thể mất cả trăm mili giây, không được giữ hook bàn phím.
pub fn play(vietnamese: bool) {
    let _ = std::thread::Builder::new()
        .name("envi-sound".to_owned())
        .spawn(move || {
            let wav = switch_tone(vietnamese);
            // SAFETY: `wav` là tệp WAV đầy đủ, sống tới khi PlaySoundW (đồng bộ) trả về.
            unsafe {
                let _ = PlaySoundW(
                    wav.as_ptr().cast(),
                    ptr::null_mut(),
                    SND_SYNC | SND_NODEFAULT | SND_MEMORY,
                );
            }
        });
}
