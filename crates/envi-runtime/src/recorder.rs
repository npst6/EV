//! "Hộp đen" cho lỗi gõ (chủ dự án đồng ý 25/12/2026): giữ đoạn phím gần nhất trong RAM, chỉ
//! ghi ra đĩa khi người dùng chủ động bấm lưu. Vì sao: lỗi gõ chập chờn không tả lại được bằng lời.
//! Ô mật khẩu phải gọi `clear`, không bao giờ `record`.

use std::collections::VecDeque;

const MAX_STROKES: usize = 400;

/// Xóa trắng toàn bộ dung lượng chuỗi trong RAM (không `unsafe`) để tránh lưu vết phím sau khi hủy.
fn zeroize_string(s: &mut String) {
    let cap = s.capacity();
    if cap == 0 {
        return;
    }
    s.clear();
    for _ in 0..cap {
        s.push('\0');
    }
    std::hint::black_box(s.as_bytes());
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    s.clear();
}

#[derive(Debug)]
struct Stroke {
    key: char,
    delete: usize,
    insert: String,
}

impl Drop for Stroke {
    fn drop(&mut self) {
        self.key = '\0';
        zeroize_string(&mut self.insert);
    }
}

/// Ký hiệu phím trùng với ca kiểm `adversarial_tests`: `<` Backspace, `◎` bộ gõ bị đặt lại.
#[derive(Debug, Default)]
pub struct TypingRecorder {
    strokes: VecDeque<Stroke>,
}

impl Drop for TypingRecorder {
    fn drop(&mut self) {
        self.clear();
    }
}

impl TypingRecorder {
    /// `delete` / `insert`: phím này làm màn hình mất bao nhiêu ký tự và thêm chữ gì.
    pub fn record(&mut self, key: char, delete: usize, insert: &str) {
        // Click liên tục không được đẩy hết phím thật ra khỏi bộ đệm.
        if key == '◎' && self.strokes.back().is_some_and(|s| s.key == '◎') {
            return;
        }
        if self.strokes.len() >= MAX_STROKES {
            self.strokes.pop_front();
        }
        self.strokes.push_back(Stroke {
            key,
            delete,
            insert: insert.to_owned(),
        });
    }

    pub fn clear(&mut self) {
        self.strokes.clear();
    }

    /// Hai dòng: chuỗi phím đã bấm và chữ hiện ra theo bộ gõ. Rỗng nếu chưa có gì.
    #[must_use]
    pub fn report(&self) -> String {
        if self.strokes.iter().all(|s| s.key == '◎') {
            return String::new();
        }
        let keys: String = self.strokes.iter().map(|s| s.key).collect();
        let mut screen = String::new();
        for stroke in &self.strokes {
            for _ in 0..stroke.delete {
                screen.pop();
            }
            screen.push_str(&stroke.insert);
        }
        format!("phím: {keys:?}\nchữ:  {screen:?}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_keys_and_resulting_text() {
        let mut r = TypingRecorder::default();
        r.record('a', 0, "a");
        r.record('s', 1, "á");
        r.record(' ', 0, " ");
        r.record('<', 1, "");
        r.record('◎', 0, "");
        assert_eq!(r.report(), "phím: \"as <◎\"\nchữ:  \"á\"\n");
    }

    #[test]
    fn keeps_only_recent_keys_and_clears_completely() {
        let mut r = TypingRecorder::default();
        for _ in 0..MAX_STROKES {
            r.record('a', 0, "a");
        }
        r.record('z', 0, "z");
        let report = r.report();
        assert_eq!(report.matches('a').count(), 2 * (MAX_STROKES - 1));
        r.clear();
        assert_eq!(r.report(), "");
        r.record('◎', 0, "");
        assert_eq!(r.report(), "", "chỉ có dấu đặt lại thì chưa có gì để lưu");
    }
}
