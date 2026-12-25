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
        envi_mobile_field_changed, envi_mobile_free, envi_mobile_free_string, envi_mobile_new,
        envi_mobile_on_tap, EnViMobileActionKind,
    };
    use std::ffi::CStr;
    use std::ptr;

    // SAFETY: Testing explicit NULL guards.
    unsafe {
        envi_mobile_free(ptr::null_mut());
        envi_mobile_free_string(ptr::null_mut());
        assert_eq!(envi_mobile_field_changed(ptr::null_mut(), 0), 0);
    }

    let h = envi_mobile_new(0, 0, 1); // Android, Telex, Modern
    assert!(!h.is_null());
    let mut last = String::new();
    for (i, ch) in "hoaf".chars().enumerate() {
        // SAFETY: Live handle with exclusive test access.
        let r = unsafe { envi_mobile_on_tap(h, 0, ch as u32, (i as u64 + 1) * 10) };
        assert_eq!(r.kind, EnViMobileActionKind::SetComposingText);
        assert!(!r.text_utf8.is_null());
        // SAFETY: Non-null C string returned by `envi_mobile_on_tap`.
        last = unsafe { CStr::from_ptr(r.text_utf8) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: Freed once.
        unsafe { envi_mobile_free_string(r.text_utf8) };
    }
    assert_eq!(last, "hoà");
    // SAFETY: Freed once.
    unsafe { envi_mobile_free(h) };
}

/// Kiểm thử phủ kín C-ABI `adapter-mobile/src/ffi.rs` (Android + iOS, VNI/VIQR, Space/Backspace/Enter, password, NULL).
#[test]
#[allow(unsafe_code)]
fn mobile_ffi_exhaustive_platforms_methods_and_keys() {
    use adapter_mobile::ffi::*;
    use std::ptr;
    // SAFETY: Kiểm thử NULL guards và vòng đời handle đơn luồng.
    unsafe {
        assert_eq!(envi_mobile_field_changed(ptr::null_mut(), 0), 0);
        let nr = envi_mobile_on_tap(ptr::null_mut(), 0, 'a' as u32, 1);
        assert_eq!(nr.kind, EnViMobileActionKind::PassThrough);
    }
    for (platform, method, tone) in [(0u8, 0u8, 1u8), (1, 1, 0), (0, 2, 1)] {
        let h = envi_mobile_new(platform, method, tone);
        assert!(!h.is_null());
        // SAFETY: `h` hợp lệ, dùng đơn luồng.
        unsafe {
            assert!(envi_mobile_field_changed(h, 0) > 0);
            for (i, ch) in "ca".chars().enumerate() {
                let r = envi_mobile_on_tap(h, 0, ch as u32, (i as u64 + 1) * 10);
                envi_mobile_free_string(r.text_utf8);
            }
            // Backspace (1), Space (2), Enter (3), unknown key kind (9)
            for kind in [1u8, 2, 3, 9] {
                let r = envi_mobile_on_tap(h, kind, 0, 50 + u64::from(kind));
                envi_mobile_free_string(r.text_utf8);
            }
            // Password field -> PassThrough
            let _ = envi_mobile_field_changed(h, 1);
            let pw = envi_mobile_on_tap(h, 0, 'a' as u32, 90);
            assert_eq!(pw.kind, EnViMobileActionKind::PassThrough);
            envi_mobile_free_string(pw.text_utf8);
            envi_mobile_free(h);
        }
    }
}
