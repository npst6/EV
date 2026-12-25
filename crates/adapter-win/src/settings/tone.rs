// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Hai nốt báo chuyển Việt – Anh, tạo trong bộ nhớ dưới dạng tệp WAV.

const RATE: u32 = 22_050;
const MILLIS: u32 = 90;

/// Tiếng Việt nốt cao, tiếng Anh nốt thấp: nghe là biết vừa sang bên nào.
pub fn switch_tone(vietnamese: bool) -> Vec<u8> {
    let pitch = if vietnamese { 988.0 } else { 587.0 };
    let count = RATE * MILLIS / 1000;
    let bytes = count * 2;
    let mut wav = Vec::with_capacity(44 + bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&bytes.to_le_bytes());
    for i in 0..count {
        let t = i as f32 / RATE as f32;
        let done = i as f32 / count as f32;
        // Vào nhanh rồi tắt dần để không nghe tiếng "tạch" ở hai đầu.
        let volume = (done * 20.0).min(1.0) * (1.0 - done).powi(2) * 0.22;
        let sample = (t * pitch * std::f32::consts::TAU).sin() * volume;
        wav.extend_from_slice(&((sample * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    wav
}
