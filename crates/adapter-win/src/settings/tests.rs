// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Kiểm phần không cần Windows: mọi trang × Việt / Anh, có và không có dữ liệu.

use std::collections::{BTreeMap, BTreeSet};

use envi_runtime::{Appearance, EnViRuntimeConfig, UiLanguage};

use super::layout::{self, Font, Kind, Layout, Measure, Rect, CONTENT_W, CONTENT_X, WINDOW_H};
use super::model::{Action, Choice, Field, Item, Page, Toggle, MAX_LISTED};
use super::pages::View;
use super::palette::{palette, tile, tile_top, Rgb};
use super::text::Lang;
use super::{macro_file, tone};

/// Ước lượng hơi rộng tay so với Segoe UI: đạt ở đây thì trên máy thật còn dư chỗ.
struct Estimate;

impl Measure for Estimate {
    fn width(&self, text: &str, font: Font) -> f32 {
        let size = match font {
            Font::Title => 24.0,
            Font::Brand => 17.0,
            Font::Heading | Font::Strong => 13.8,
            Font::Body => 13.0,
            Font::Small => 11.0,
            Font::Icon(size) => f32::from(size),
        };
        let em = |c: char| match c {
            'i' | 'l' | 'j' | 'ị' | 'ỉ' | 'í' | 'I' | '.' | ',' | ':' | ';' | '!' | '\'' => {
                0.27
            }
            ' ' | 'f' | 't' | 'r' | '(' | ')' | '/' | '-' | '·' => 0.36,
            'm' | 'w' | 'M' | 'W' | '→' | '…' => 0.92,
            c if c.is_uppercase() => 0.68,
            _ => 0.56,
        };
        text.chars().map(em).sum::<f32>() * size
    }
}

fn samples() -> [View; 2] {
    let cfg = EnViRuntimeConfig {
        macros: BTreeMap::from([
            ("dc".to_owned(), "12 Phố Thử\nHà Nội".to_owned()),
            ("kg".to_owned(), "Kính gửi".to_owned()),
        ]),
        bypass_apps: vec!["app-thu.exe".to_owned(), "hai.exe".to_owned()],
        remote_hosts: vec!["MAY-THU".to_owned()],
        ..EnViRuntimeConfig::default()
    };
    let full = View {
        cfg,
        elevated: true,
        selected_macro: Some(1),
        app_names: vec!["App Thu".to_owned(), "Hai".to_owned()],
        running: vec!["Ba".to_owned()],
        picked: 0,
    };
    [View::default(), full]
}

fn each_layout(mut check: impl FnMut(&str, &View, Lang, &Layout)) {
    for view in samples() {
        for lang in [Lang::Vi, Lang::En] {
            for page in Page::ALL {
                let layout = layout::build(page, &view, lang, WINDOW_H, &Estimate);
                let name = format!("{page:?} {lang:?} {} từ tắt", view.cfg.macros.len());
                check(&name, &view, lang, &layout);
            }
        }
    }
}

fn overlap(a: Rect, b: Rect) -> bool {
    let e = 0.01;
    a.x + e < b.right() && b.x + e < a.right() && a.y + e < b.bottom() && b.y + e < a.bottom()
}

fn inside(inner: Rect, outer: Rect) -> bool {
    let e = 0.01;
    inner.x + e >= outer.x
        && inner.y + e >= outer.y
        && inner.right() <= outer.right() + e
        && inner.bottom() <= outer.bottom() + e
}

#[test]
fn rows_never_overlap_and_stay_inside_cards_of_equal_width() {
    each_layout(|name, _, _, layout| {
        assert!(!layout.cards.is_empty(), "{name}");
        for card in &layout.cards {
            assert_eq!((card.x, card.w), (CONTENT_X, CONTENT_W), "{name}");
        }
        for (i, row) in layout.rows.iter().enumerate() {
            assert!(
                layout.cards.iter().any(|card| inside(*row, *card)),
                "{name}: hàng {i} tràn khỏi thẻ"
            );
            for other in &layout.rows[i + 1..] {
                assert!(!overlap(*row, *other), "{name}: hàng {i} bị đè");
            }
        }
        for (i, card) in layout.cards.iter().enumerate() {
            for other in &layout.cards[i + 1..] {
                assert!(!overlap(*card, *other), "{name}: thẻ {i} bị đè");
            }
            assert!(card.bottom() < layout.height, "{name}: thẻ {i} bị cắt đáy");
        }
    });
}

/// Làm tròn ra pixel ở 100–200% không được đẻ ra khe hở hay chồng lấn giữa các hàng.
#[test]
fn rows_still_touch_exactly_after_rounding_to_pixels() {
    each_layout(|name, _, _, layout| {
        for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
            let px = |v: f32| (v * scale).round() as i32;
            for pair in layout.rows.windows(2) {
                if (pair[0].bottom() - pair[1].y).abs() < 0.01 {
                    assert_eq!(px(pair[0].bottom()), px(pair[1].y), "{name} {scale}");
                }
            }
        }
    });
}

#[test]
fn text_fits_and_never_runs_under_a_control() {
    each_layout(|name, _, _, layout| {
        let controls: Vec<Rect> = layout
            .body
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    Kind::Switch(_) | Kind::Track | Kind::Dropdown | Kind::Button { .. }
                )
            })
            .map(|e| e.rect)
            .collect();
        for element in layout.body.iter().chain(&layout.side) {
            let Kind::Text { text, font, .. } = &element.kind else {
                continue;
            };
            let need = Estimate.width(text, *font);
            assert!(
                need <= element.rect.w,
                "{name}: '{text}' cần {need}, chỉ có {}",
                element.rect.w
            );
            for control in &controls {
                assert!(
                    !overlap(element.rect, *control) || inside(element.rect, *control),
                    "{name}: '{text}' chui dưới điều khiển"
                );
            }
        }
    });
}

#[test]
fn every_control_is_named_unique_and_separate() {
    each_layout(|name, _, _, layout| {
        let ids: BTreeSet<u16> = layout.widgets.iter().map(|w| w.id).collect();
        assert_eq!(ids.len(), layout.widgets.len(), "{name}: trùng số hiệu");
        for (i, widget) in layout.widgets.iter().enumerate() {
            assert!(!widget.name.trim().is_empty(), "{name}: {}", widget.id);
            for other in &layout.widgets[i + 1..] {
                assert!(
                    !overlap(widget.rect, other.rect),
                    "{name}: {} đè {}",
                    widget.id,
                    other.id
                );
            }
        }
        // Tab phải vào được từng nhóm, nếu không thì có chỗ bàn phím không tới.
        let mut reachable = true;
        for widget in &layout.widgets {
            if widget.starts_group {
                assert!(
                    reachable,
                    "{name}: trước {} có nhóm không vào được",
                    widget.id
                );
                reachable = false;
            }
            reachable |= widget.tab_stop;
        }
        assert!(reachable, "{name}");
    });
}

#[test]
fn english_pages_have_no_vietnamese_outside_examples() {
    let user_data = ["12 Phố Thử Hà Nội", "Kính gửi"];
    let examples = [
        "Tiếng Việt",
        "Việt Nam",
        "hoà",
        "thuý",
        "hòa",
        "thúy",
        "â",
        "ư",
    ];
    let marked = |c: char| "ăâđêôơưàáãèéìíòóõùúýĩũ".contains(c) || ('ạ'..='ỹ').contains(&c);
    each_layout(|name, _, lang, layout| {
        if lang != Lang::En {
            return;
        }
        let drawn = layout
            .body
            .iter()
            .chain(&layout.side)
            .filter_map(|e| match &e.kind {
                Kind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            });
        let spoken = layout.widgets.iter().map(|w| w.name.as_str());
        for text in drawn.chain(spoken) {
            let rest = user_data
                .iter()
                .chain(&examples)
                .fold(text.to_owned(), |t, sample| t.replace(sample, ""));
            assert!(
                !rest.to_lowercase().chars().any(marked),
                "{name}: còn tiếng Việt '{text}'"
            );
        }
        for choice in Choice::SAVED {
            for option in choice.options() {
                let text = option.get(Lang::En).replace("Tiếng Việt", "");
                assert!(!text.to_lowercase().chars().any(marked), "{text}");
            }
        }
    });
}

#[test]
fn each_switch_changes_exactly_one_setting() {
    for start in [false, true] {
        let mut base = EnViRuntimeConfig::default();
        for toggle in Toggle::ALL {
            toggle.set(&mut base, start);
        }
        for toggle in Toggle::ALL {
            let mut cfg = base.clone();
            toggle.set(&mut cfg, !start);
            assert_ne!(cfg, base, "{toggle:?} không đổi gì");
            for other in Toggle::ALL {
                assert_eq!(
                    other.get(&cfg),
                    start != (other == toggle),
                    "{toggle:?} {other:?}"
                );
            }
            toggle.set(&mut cfg, start);
            assert_eq!(cfg, base, "{toggle:?} đổi cả thứ khác");
        }
    }
}

#[test]
fn each_choice_changes_only_itself_and_survives_saving() {
    for choice in Choice::SAVED {
        for index in 0..choice.options().len() {
            let mut cfg = EnViRuntimeConfig::default();
            choice.set(&mut cfg, index);
            assert_eq!(choice.get(&cfg), index, "{choice:?}");
            let saved = envi_runtime::serialize_config(&cfg, None);
            assert_eq!(
                envi_runtime::parse_config_json(&saved),
                cfg,
                "{choice:?} {index}"
            );
            choice.set(&mut cfg, 0);
            assert_eq!(
                cfg,
                EnViRuntimeConfig::default(),
                "{choice:?} đổi cả thứ khác"
            );
            choice.set(&mut cfg, 99);
            assert_eq!(cfg, EnViRuntimeConfig::default());
        }
    }
    let mut cfg = EnViRuntimeConfig::default();
    Choice::Appearance.set(&mut cfg, 2);
    Choice::Language.set(&mut cfg, 1);
    assert_eq!(cfg.appearance, Appearance::Dark);
    assert_eq!(cfg.ui_language, UiLanguage::Vietnamese);
}

#[test]
fn every_setting_is_on_exactly_one_page() {
    let mut seen = Vec::new();
    for page in Page::ALL {
        let layout = layout::build(page, &samples()[1], Lang::Vi, WINDOW_H, &Estimate);
        seen.extend(layout.widgets.iter().filter(|w| !w.fixed).map(|w| w.id));
    }
    for id in Toggle::ALL.into_iter().map(Toggle::id).chain([
        Choice::Hotkey.id(),
        Choice::Remote.id(),
        Choice::Language.id(),
        Choice::Method.id() + 2,
        Choice::Appearance.id() + 2,
    ]) {
        assert_eq!(seen.iter().filter(|s| **s == id).count(), 1, "{id}");
    }
}

#[test]
fn control_numbers_map_back_and_keep_the_ones_scripts_use() {
    assert_eq!(Toggle::Enabled.id(), 2001);
    assert_eq!(Toggle::ModernTone.id(), 2004);
    let mut all = BTreeSet::new();
    for page in Page::ALL {
        assert_eq!(Page::from_id(page.id()), Some(page));
        assert!(all.insert(page.id()));
    }
    for toggle in Toggle::ALL {
        assert_eq!(Toggle::from_id(toggle.id()), Some(toggle));
        assert!(all.insert(toggle.id()));
    }
    for action in Action::ALL {
        assert_eq!(Action::from_id(action.id()), Some(action));
        assert!(all.insert(action.id()));
    }
    for field in Field::ALL {
        assert!(all.insert(field.id()));
    }
    for choice in Choice::SAVED.into_iter().chain([Choice::RunningApp]) {
        match Choice::segment_from_id(choice.id()) {
            Some(found) => {
                assert_eq!(found, (choice, 0));
                assert_eq!(Choice::segment_from_id(choice.id() + 2), Some((choice, 2)));
                assert!((0..3).all(|i| all.insert(choice.id() + i)));
            }
            None => {
                assert_eq!(Choice::dropdown_from_id(choice.id()), Some(choice));
                assert!(all.insert(choice.id()));
            }
        }
    }
    for index in [0, 7, MAX_LISTED - 1] {
        for item in [
            Item::Macro(index),
            Item::RemoveApp(index),
            Item::RemoveHost(index),
        ] {
            assert_eq!(Item::from_id(item.id()), Some(item));
            assert!(all.insert(item.id()));
        }
    }
    assert!(all
        .iter()
        .all(|id| Item::from_id(*id).is_none() || *id >= 3000));
}

#[test]
fn huge_macro_lists_stay_within_the_window_handle_limit() {
    let mut view = View::default();
    for i in 0..5_000 {
        view.cfg.macros.insert(format!("k{i:04}"), "x".to_owned());
    }
    let layout = layout::build(Page::Macros, &view, Lang::Vi, WINDOW_H, &Estimate);
    assert!(layout.widgets.len() < MAX_LISTED + 40);
    assert!(layout
        .body
        .iter()
        .any(|e| matches!(&e.kind, Kind::Text { text, .. } if text.contains("4500"))));
}

#[test]
fn macro_file_matches_the_mac_format_and_keeps_line_breaks() {
    let mut macros = BTreeMap::from([
        ("dc".to_owned(), "12 Phố Thử\r\nHà Nội".to_owned()),
        ("gio".to_owned(), "8:30".to_owned()),
    ]);
    let before = macros.clone();
    let file = macro_file::format(&macros);
    assert_eq!(file, "dc:12 Phố Thử Hà Nội\r\ngio:8:30\r\n");
    macro_file::merge(&mut macros, macro_file::parse(&file));
    assert_eq!(macros, before, "nhập lại tệp vừa xuất không được đổi gì");

    let other = macro_file::parse(
        "\u{feff}# ghi chú\n\nhn : Hà Nội\nvn = Việt Nam\n:x\ny:\nkhông có dấu\n",
    );
    assert_eq!(other.len(), 2);
    assert_eq!(other["hn"], "Hà Nội");
    assert_eq!(other["vn"], "Việt Nam");
    macro_file::merge(
        &mut macros,
        BTreeMap::from([("dc".to_owned(), "Huế".to_owned())]),
    );
    assert_eq!(macros["dc"], "Huế", "từ trùng lấy theo tệp nhập");
}

#[test]
fn colors_match_the_design_document() {
    let (light, dark) = (palette(false), palette(true));
    assert_eq!((light.accent, dark.accent), (Rgb(0x0088FF), Rgb(0x0091FF)));
    assert_eq!((light.card, dark.card), (Rgb(0xF7F7F7), Rgb(0x282828)));
    assert_eq!(light.text.over(light.window), Rgb(0x262626));
    assert_eq!(dark.hover.over(Rgb(0)), Rgb(0x0B0B0B));
    assert_eq!(Rgb(0).mix(Rgb::WHITE, 2.0), Rgb::WHITE);
    for page in Page::ALL {
        for night in [false, true] {
            let color = tile(page, night);
            let lighter = tile_top(color).channels();
            assert!(lighter.iter().zip(color.channels()).all(|(a, b)| *a >= b));
        }
    }
}

#[test]
fn switch_tones_are_valid_short_and_different() {
    let (vi, en) = (tone::switch_tone(true), tone::switch_tone(false));
    assert_ne!(vi, en);
    for wav in [vi, en] {
        assert!(wav.starts_with(b"RIFF") && &wav[8..16] == b"WAVEfmt ");
        let size = u32::from_le_bytes([wav[4], wav[5], wav[6], wav[7]]) as usize;
        assert_eq!(size + 8, wav.len());
        assert!(wav.len() < 10_000);
    }
}

#[test]
fn app_icon_picks_a_sharp_enough_image_and_survives_damage() {
    let ico = include_bytes!("../../../../packaging/windows/EnVi.ico");
    let width = |want| {
        let png = super::ico::best_image(ico, want).unwrap_or_default();
        assert!(png.starts_with(b"\x89PNG"), "{want}");
        u32::from_be_bytes([png[16], png[17], png[18], png[19]])
    };
    assert_eq!(
        [16, 20, 34, 96, 256, 400].map(width),
        [16, 32, 48, 256, 256, 256]
    );
    for cut in [0, 5, 6, 30, 200] {
        assert!(super::ico::best_image(&ico[..cut], 32).is_none(), "{cut}");
    }
}
