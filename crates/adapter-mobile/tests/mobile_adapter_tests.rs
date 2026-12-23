// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use adapter_mobile::{
    MobileDirective, MobileKey, MobilePlatform, MobileSession, IOS_SAFE_DICT_BYTES,
};
use ime_protocol::LayoutConfig;

#[test]
fn mobile_android_composing_and_ios_ram_ceiling_and_proxy_delta() {
    // 1. Android InputMethodService uses SetComposingText / CommitText
    let mut android = MobileSession::new(LayoutConfig::default(), MobilePlatform::Android);
    assert!(android.max_dict_bytes() <= IOS_SAFE_DICT_BYTES);
    let mut last = MobileDirective::NoOp;
    for (i, ch) in "vieetj".chars().enumerate() {
        last = android.on_tap(MobileKey::Char(ch), (i as u64 + 1) * 10);
    }
    assert!(matches!(
        last,
        MobileDirective::SetComposingText { ref text, .. } if text == "việt"
    ));
    assert!(matches!(
        android.on_tap(MobileKey::Space, 100),
        MobileDirective::CommitText { ref text, .. } if text == "việt "
    ));

    // 2. iOS Keyboard Extension enforces 256 KiB cap, zero Full Access, and bounded UITextDocumentProxy delta
    let mut ios = MobileSession::new(
        LayoutConfig {
            max_dict_bytes: 10 * 1024 * 1024, // attempt 10 MB -> clamped to 256 KiB
            clipboard_fallback_allowed: true, // forced false on mobile
            ..LayoutConfig::default()
        },
        MobilePlatform::IosExtension,
    );
    assert_eq!(ios.max_dict_bytes(), IOS_SAFE_DICT_BYTES);
    let _ = ios.on_tap(MobileKey::Char('h'), 10);
    let _ = ios.on_tap(MobileKey::Char('o'), 20);
    let _ = ios.on_tap(MobileKey::Char('a'), 30);
    let d = ios.on_tap(MobileKey::Char('f'), 40);
    assert!(matches!(
        d,
        MobileDirective::IosProxyDelta { delete_backward_count: 1, ref insert_text, .. } if insert_text == "à"
    ));

    // Password field -> PassThrough
    let _ = ios.on_input_field_changed(true);
    assert_eq!(
        ios.on_tap(MobileKey::Char('a'), 50),
        MobileDirective::PassThrough
    );
}

#[test]
#[allow(unsafe_code)]
fn mobile_ffi_c_abi_roundtrip_and_null_safety() {
    use adapter_mobile::ffi::{
        vietime_mobile_field_changed, vietime_mobile_free, vietime_mobile_free_string,
        vietime_mobile_new, vietime_mobile_on_tap, VietImeMobileActionKind,
    };
    use std::ffi::CStr;
    use std::ptr;

    // SAFETY: Testing explicit NULL guards.
    unsafe {
        vietime_mobile_free(ptr::null_mut());
        vietime_mobile_free_string(ptr::null_mut());
        assert_eq!(vietime_mobile_field_changed(ptr::null_mut(), 0), 0);
    }

    let h = vietime_mobile_new(0, 0, 1); // Android, Telex, Modern
    assert!(!h.is_null());
    let mut last = String::new();
    for (i, ch) in "hoaf".chars().enumerate() {
        // SAFETY: Live handle with exclusive test access.
        let r = unsafe { vietime_mobile_on_tap(h, 0, ch as u32, (i as u64 + 1) * 10) };
        assert_eq!(r.kind, VietImeMobileActionKind::SetComposingText);
        assert!(!r.text_utf8.is_null());
        // SAFETY: Non-null C string returned by `vietime_mobile_on_tap`.
        last = unsafe { CStr::from_ptr(r.text_utf8) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: Freed once.
        unsafe { vietime_mobile_free_string(r.text_utf8) };
    }
    assert_eq!(last, "hoà");
    // SAFETY: Freed once.
    unsafe { vietime_mobile_free(h) };
}
