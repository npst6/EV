// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Phát hiện khóa bàn phím (Secure Event Input) trên macOS qua Apple Carbon HIToolbox (`IsSecureEventInputEnabled`).
//!
//! Hỗ trợ macOS 10.15+ (Apple Silicon / Intel) với `Carbon.framework`.

/// Giao diện trừu tượng phát hiện Secure Event Input giúp `MacImkSession` kiểm thử đơn vị 100%.
pub trait SecureInputDetector: std::fmt::Debug {
    fn is_secure_input_enabled(&self) -> bool;
}

/// Cảm biến thật trên macOS gọi `Carbon.framework::IsSecureEventInputEnabled()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct MacCarbonSecureInput;

impl SecureInputDetector for MacCarbonSecureInput {
    fn is_secure_input_enabled(&self) -> bool {
        is_secure_event_input_enabled()
    }
}

#[cfg(target_os = "macos")]
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    /// API của Apple HIToolbox: `Boolean IsSecureEventInputEnabled(void);` (`0 == false`).
    fn IsSecureEventInputEnabled() -> u8;
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod mac_cache {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::OnceLock;
    use std::time::Instant;

    static START: OnceLock<Instant> = OnceLock::new();
    /// Biến nguyên tử đơn từ đóng gói `(timestamp_ms << 1) | active_bit` theo thứ tự Acquire/Release
    /// để Apple Silicon (ARM64) không bao giờ đọc phải cặp `(thời điểm, cờ)` bị xé nửa. `0` = chưa có cache.
    static PACKED_STATE: AtomicU64 = AtomicU64::new(0);

    pub fn invalidate() {
        PACKED_STATE.store(0, Ordering::Release);
    }

    pub fn is_enabled() -> bool {
        let now_ms = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
        let packed = PACKED_STATE.load(Ordering::Acquire);
        if packed != 0 {
            let prev_ms = packed >> 1;
            if now_ms.saturating_sub(prev_ms) < 100 {
                return (packed & 1) != 0;
            }
        }
        // SAFETY: `IsSecureEventInputEnabled` là hàm C không tham số, không tác dụng phụ và an toàn đa luồng
        // của Carbon HIToolbox, trả về `Boolean` (`u8`: 0 = tắt, khác 0 = đang bật).
        let active = unsafe { super::IsSecureEventInputEnabled() != 0 };
        let ts = now_ms.max(1) & ((1u64 << 63) - 1);
        PACKED_STATE.store((ts << 1) | u64::from(active), Ordering::Release);
        active
    }
}

/// Xóa ngay bộ nhớ đệm trạng thái Secure Event Input (gọi khi đổi cửa sổ, nhấn `Tab`, `Enter` hoặc click chuột
/// để ô mật khẩu không bị dính cửa sổ đệm cũ 100ms).
pub fn invalidate_secure_input_cache() {
    #[cfg(target_os = "macos")]
    mac_cache::invalidate();
}

/// Trả về `true` khi macOS đang bật Secure Event Input (ô mật khẩu, Terminal Secure Entry, sudo, Keychain).
#[must_use]
#[allow(unsafe_code)]
pub fn is_secure_event_input_enabled() -> bool {
    #[cfg(target_os = "macos")]
    {
        mac_cache::is_enabled()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}
