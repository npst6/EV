// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Phím bị giữ hơi lâu tự lặp. Máy đặt lặp phím nhanh chỉ cần giữ 0,2 giây, nên nhịp lặp đầu gần như luôn là
//! lỡ tay: thả nó vào chữ thì "động" thành "độngj", "đa" thành "dda" (người dùng gặp 25/12/2026).

/// Giữ lâu hơn mức này mới coi là cố ý kéo dài chữ ("ơiiii").
pub const DELIBERATE_HOLD_MS: u64 = 700;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPress {
    Fresh,
    /// Nhịp lặp do lỡ tay: bỏ đi, từ đang gõ giữ nguyên.
    Slip,
    Held,
}

#[derive(Debug, Clone, Default)]
pub struct HeldKey {
    down: Option<(u32, u64)>,
}

impl HeldKey {
    pub fn press(&mut self, key: u32, now_ms: u64, is_repeat: bool) -> KeyPress {
        if !is_repeat {
            self.down = Some((key, now_ms));
            return KeyPress::Fresh;
        }
        match self.down {
            Some((held, since))
                if held == key && now_ms.saturating_sub(since) < DELIBERATE_HOLD_MS =>
            {
                KeyPress::Slip
            }
            _ => KeyPress::Held,
        }
    }
}
