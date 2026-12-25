// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Chọn ảnh trong tệp `.ico`.

/// Ảnh nhỏ nhất vẫn đủ `want` pixel; không có thì lấy ảnh lớn nhất để khỏi bị phóng to quá nhiều.
pub fn best_image(ico: &[u8], want: u32) -> Option<&[u8]> {
    let number = |at: usize, len: usize| -> Option<usize> {
        let bytes = ico.get(at..at + len)?;
        Some(bytes.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b)))
    };
    let mut best: Option<(u32, &[u8])> = None;
    for i in 0..number(4, 2)? {
        let at = 6 + i * 16;
        // Trong tệp .ico, bề rộng 0 nghĩa là 256.
        let size = match number(at, 1)? {
            0 => 256,
            n => n as u32,
        };
        let start = number(at + 12, 4)?;
        let image = ico.get(start..start.checked_add(number(at + 8, 4)?)?)?;
        let better = match best {
            None => true,
            Some((old, _)) if old < want => size > old,
            Some((old, _)) => size >= want && size < old,
        };
        if better {
            best = Some((size, image));
        }
    }
    best.map(|(_, image)| image)
}
