// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Bộ tự nhận diện phần cứng và tinh chỉnh tài nguyên thích ứng (không phụ thuộc ngoài) cho EnVi.
//!
//! Tự động phát hiện kiến trúc CPU, số nhân và loại hệ điều hành lúc khởi động để chọn
//! trần RAM, nhịp bơm phím và tác vụ nền phù hợp cho macOS, Windows, Linux, iOS, Android và WASM.

use ime_protocol::LayoutConfig;

/// Phân hạng phần cứng tổng quát nhận diện lúc chạy (không cần gọi FFI/unsafe).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareTier {
    /// Máy tính đa nhân hiệu năng cao (Apple Silicon, x86_64 hiện đại từ 4 luồng trở lên).
    DesktopHighPerf,
    /// Máy tính ít nhân hoặc ưu tiên tiết kiệm pin (1–3 luồng).
    DesktopLowPower,
    /// Tiện ích bàn phím di động iOS / Android (trần RAM chặt, không chạy nền).
    MobileConstrained,
    /// Môi trường WebAssembly trên trình duyệt (bộ nhớ tuyến tính tối giản).
    WebAssembly,
}

/// Bộ tham số chạy đã tinh chỉnh tương ứng với từng hạng phần cứng `HardwareTier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareTuning {
    pub tier: HardwareTier,
    pub logical_cores: usize,
    pub max_dict_bytes: usize,
    pub lag_threshold_ms: u32,
    pub legacy_inject_pacing_us: u32,
    pub reduce_gpu_effects: bool,
}

impl HardwareTuning {
    /// Nhận diện an toàn phần cứng máy hiện tại và trả về cấu hình tinh chỉnh phù hợp.
    #[must_use]
    pub fn detect() -> Self {
        let cores = std::thread::available_parallelism()
            .map(std::num::NonZeroUsize::get)
            .unwrap_or(1);

        let tier = if cfg!(target_arch = "wasm32") {
            HardwareTier::WebAssembly
        } else if cfg!(any(target_os = "ios", target_os = "android")) {
            HardwareTier::MobileConstrained
        } else if cores >= 4 {
            HardwareTier::DesktopHighPerf
        } else {
            HardwareTier::DesktopLowPower
        };

        Self::for_tier(tier, cores)
    }

    /// Bảng thông số cố định cho từng hạng phần cứng và số luồng xử lý.
    #[must_use]
    pub const fn for_tier(tier: HardwareTier, logical_cores: usize) -> Self {
        match tier {
            HardwareTier::DesktopHighPerf => Self {
                tier,
                logical_cores,
                max_dict_bytes: 256 * 1024,
                lag_threshold_ms: 250,
                legacy_inject_pacing_us: if cfg!(target_arch = "aarch64") {
                    350
                } else {
                    600
                },
                reduce_gpu_effects: false,
            },
            HardwareTier::DesktopLowPower => Self {
                tier,
                logical_cores,
                max_dict_bytes: 128 * 1024,
                lag_threshold_ms: 350,
                legacy_inject_pacing_us: 900,
                reduce_gpu_effects: true,
            },
            HardwareTier::MobileConstrained => Self {
                tier,
                logical_cores,
                max_dict_bytes: 64 * 1024,
                lag_threshold_ms: 350,
                legacy_inject_pacing_us: 0,
                reduce_gpu_effects: true,
            },
            HardwareTier::WebAssembly => Self {
                tier,
                logical_cores,
                max_dict_bytes: 64 * 1024,
                lag_threshold_ms: 400,
                legacy_inject_pacing_us: 0,
                reduce_gpu_effects: true,
            },
        }
    }

    /// Áp dụng hồ sơ phần cứng này lên cấu hình bộ gõ `LayoutConfig`.
    #[must_use]
    pub fn apply_to_config(self, mut cfg: LayoutConfig) -> LayoutConfig {
        cfg.max_dict_bytes = self.max_dict_bytes;
        cfg.max_lag_ms = self.lag_threshold_ms;
        cfg
    }
}
