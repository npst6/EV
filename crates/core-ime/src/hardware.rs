// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Zero-dependency runtime hardware profiler & adaptive resource tuner for EnVi.
//!
//! Automatically detects CPU architecture, core count, and OS class at startup to tune
//! memory ceilings, keystroke pacing, and background work for macOS (Apple Silicon / Intel),
//! Windows (x64 / ARM64), Linux, iOS, Android, and WebAssembly.

use ime_protocol::LayoutConfig;

/// Broad hardware class detected at runtime without OS-specific unsafe calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareTier {
    /// Multi-core desktop/workstation (Apple Silicon, modern x86_64 with >= 4 logical cores).
    DesktopHighPerf,
    /// Low-core or battery-constrained laptop / older desktop (1-3 cores).
    DesktopLowPower,
    /// iOS / Android mobile extension (strict 256 KiB RAM ceiling, zero background wakeups).
    MobileConstrained,
    /// Browser WebAssembly sandbox (minimal linear memory).
    WebAssembly,
}

/// Hardware-tuned runtime parameters derived from `HardwareTier`.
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
    /// Detect current host hardware safely and return tuned parameters.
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

    /// Deterministic tuning table for a given `HardwareTier` and logical core count.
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

    /// Apply this hardware profile onto a `LayoutConfig`.
    #[must_use]
    pub fn apply_to_config(self, mut cfg: LayoutConfig) -> LayoutConfig {
        cfg.max_dict_bytes = self.max_dict_bytes;
        cfg.max_lag_ms = self.lag_threshold_ms;
        cfg
    }
}
