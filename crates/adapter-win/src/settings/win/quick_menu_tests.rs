// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

use super::*;

fn sample_model(update_tag: &str, is_admin: bool) -> QuickMenuModel {
    QuickMenuModel {
        tray_hwnd: ptr::null_mut(),
        enabled: true,
        method: InputMethod::Telex,
        hotkey_label: "Ctrl + Shift".to_owned(),
        update_tag: update_tag.to_owned(),
        update_busy: false,
        is_admin,
        appearance: Appearance::System,
        cmd_toggle: 1,
        cmd_telex: 2,
        cmd_vni: 3,
        cmd_viqr: 4,
        cmd_update: 5,
        cmd_tcvn3_uni: 6,
        cmd_vni_uni: 7,
        cmd_strip: 8,
        cmd_upper: 9,
        cmd_lower: 10,
        cmd_title: 11,
        cmd_elevate: 12,
        cmd_settings: 13,
        cmd_exit: 14,
    }
}

#[test]
fn quick_menu_layout_has_no_overlapping_items_and_fits_height() {
    for (upd, admin) in [("", true), ("v1.0.49", false)] {
        let (items, dividers, h) = build_layout(&sample_model(upd, admin));
        assert!(items.len() >= 12);
        assert_eq!(dividers.len(), 2);
        for (i, a) in items.iter().enumerate() {
            assert!(a.rect.right() <= POPUP_W);
            assert!(a.rect.bottom() <= h);
            for b in &items[i + 1..] {
                let overlap = a.rect.x < b.rect.right()
                    && b.rect.x < a.rect.right()
                    && a.rect.y < b.rect.bottom()
                    && b.rect.y < a.rect.bottom();
                assert!(!overlap, "overlapping quick menu buttons");
            }
        }
    }
}

#[test]
fn keyboard_focus_wraps_cleanly_both_directions() {
    assert_eq!(step_focus(None, 5, true), Some(0));
    assert_eq!(step_focus(None, 5, false), Some(4));
    assert_eq!(step_focus(Some(4), 5, true), Some(0));
    assert_eq!(step_focus(Some(0), 5, false), Some(4));
    assert_eq!(step_focus(None, 0, true), None);
}
