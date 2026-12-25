//! Đoạn gõ lưu để tra lỗi: đúng phím, đúng chữ, và KHÔNG bao giờ giữ lại gì quanh ô mật khẩu.

use std::cell::Cell;
use std::rc::Rc;

use adapter_mac::imk_controller::{MacImkSession, MacKeyEvent, KVK_DELETE, KVK_SPACE};
use adapter_mac::secure_input::SecureInputDetector;
use ime_protocol::LayoutConfig;

#[derive(Debug, Clone, Default)]
struct Password(Rc<Cell<bool>>);

impl SecureInputDetector for Password {
    fn is_secure_input_enabled(&self) -> bool {
        self.0.get()
    }
}

fn press(s: &mut MacImkSession<Password>, keys: &str) {
    for ch in keys.chars() {
        let key_code = match ch {
            ' ' => KVK_SPACE,
            '<' => KVK_DELETE,
            _ => 0,
        };
        let _ = s.handle_key(&MacKeyEvent {
            key_code,
            modifier_flags: 0,
            unicode_char: (ch != '<').then_some(ch),
            timestamp_ms: 0,
            rtt_ms: 0,
            is_synthetic: false,
        });
    }
}

fn session(password: &Password) -> MacImkSession<Password> {
    let mut s = MacImkSession::with_detector(LayoutConfig::default(), password.clone());
    s.set_legacy_inject_mode(true);
    s
}

#[test]
fn log_replays_what_the_user_saw() {
    let mut s = session(&Password::default());
    press(&mut s, "tieengs vieetj<t ");
    assert_eq!(
        s.typing_report(),
        "phím: \"tieengs vieetj<t \"\nchữ:  \"tiếng việt \"\n"
    );
    s.clear_typing_log();
    assert_eq!(s.typing_report(), "");
}

#[test]
fn password_field_wipes_the_log_and_is_never_recorded() {
    let password = Password::default();
    let mut s = session(&password);
    press(&mut s, "chao ");
    password.0.set(true);
    press(&mut s, "matkhau");
    assert_eq!(s.typing_report(), "");
    password.0.set(false);
    press(&mut s, "a");
    assert_eq!(s.typing_report(), "phím: \"a\"\nchữ:  \"a\"\n");
}

/// Tiêu đề tab trình duyệt đổi giữa từ thì app Mac nạp lại đúng cấu hình cũ: từ đang gõ không được mất.
#[test]
fn reloading_the_same_config_keeps_the_word_being_typed() {
    let mut s = session(&Password::default());
    press(&mut s, "tieeng");
    let same = s.engine().config().clone();
    s.set_config(same);
    press(&mut s, "s ");
    assert!(
        s.typing_report().contains("chữ:  \"tiếng \""),
        "{}",
        s.typing_report()
    );
}
