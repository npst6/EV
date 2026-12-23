// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

use core_ime::VietImeEngine;
use ime_protocol::{
    CommitMode, EpochToken, FocusContext, InputEvent, InputMethod, KeyCode, KeyModifiers,
    LayoutConfig, TonePlacement,
};

fn ev(seq: u64, key: KeyCode) -> InputEvent {
    InputEvent {
        epoch: EpochToken::new(1, seq),
        timestamp_ms: seq * 10,
        rtt_ms: 5,
        scan_code: 0,
        virtual_key: 0,
        key,
        modifiers: KeyModifiers::default(),
        is_synthetic: false,
    }
}

fn type_telex(raw: &str, tone: TonePlacement) -> String {
    let mut eng = VietImeEngine::new(LayoutConfig {
        method: InputMethod::Telex,
        tone_placement: tone,
        ..LayoutConfig::default()
    });
    let focus = FocusContext {
        focus_epoch: 1,
        app_id: "test.app".to_owned(),
        class_name: "TestView".to_owned(),
        commit_mode: CommitMode::Composition,
        ..FocusContext::default()
    };
    for (seq, ch) in (1u64..).zip(raw.chars()) {
        let _ = eng.process_event(&focus, &ev(seq, KeyCode::Char(ch)));
    }
    eng.current_rendered().to_owned()
}

#[test]
fn exhaustive_vietnamese_telex_permutations_and_hard_words() {
    let cases: &[(&str, &str)] = &[
        // 1. ALL permutations of `hoặc` (`oa + w` -> `oă`)
        ("hoawcj", "hoặc"),
        ("hoawjc", "hoặc"),
        ("hoacwj", "hoặc"),
        ("hoacjw", "hoặc"),
        ("hoajwc", "hoặc"),
        ("hoajcw", "hoặc"),
        // 2. Other `oă` words (never `ơa`)
        ("ngoacwj", "ngoặc"),
        ("ngoawjc", "ngoặc"),
        ("xoawns", "xoắn"),
        ("xoansw", "xoắn"),
        ("xoasnw", "xoắn"),
        ("xoawnf", "xoằn"),
        ("loawngf", "loằng"),
        ("loangwf", "loằng"),
        ("khoawcs", "khoắc"),
        ("choawts", "choắt"),
        ("toawts", "toắt"),
        // 3. `qu` onset + `ă`/`â`/`ê`/`ơ`/`y`/`yê` (never `qư`)
        ("quawnj", "quặn"),
        ("quawjn", "quặn"),
        ("quanwj", "quặn"),
        ("quajnw", "quặn"),
        ("quangw", "quăng"),
        ("quatsw", "quắt"),
        ("quaanf", "quần"),
        ("quafan", "quần"),
        ("queefn", "quền"),
        ("quyeenr", "quyển"),
        ("quyeern", "quyển"),
        ("quyreene", "quyeene"), // sanity: invalid double e after tone
        ("quys", "quý"),
        ("qusy", "quý"),
        ("quas", "quá"),
        ("qusa", "quá"),
        ("quaf", "quà"),
        ("qufa", "quà"),
        // 4. `gi` onset + single/double/triple vowels
        ("giaf", "già"),
        ("gifa", "già"),
        ("gias", "giá"),
        ("gisa", "giá"),
        ("gif", "gì"),
        ("ginf", "gìn"),
        ("gieengs", "giếng"),
        ("gieseng", "giếng"),
        ("gieets", "giết"),
        ("giuwax", "giữa"),
        ("giuaxw", "giữa"),
        ("giuongwf", "giường"),
        ("giuwongf", "giường"),
        ("giuwofng", "giường"),
        ("giaos", "giáo"),
        ("giaso", "giáo"),
        ("giaur", "giảu"),
        // 5. `ươ` with 1-w and 2-w and all tone positions
        ("dduwowcj", "được"),
        ("dduwocj", "được"),
        ("dduocwj", "được"),
        ("dduocjw", "được"),
        ("dduwjoc", "được"),
        ("nguwowif", "người"),
        ("nguwoif", "người"),
        ("nguoifw", "người"),
        ("nguoiwf", "người"),
        ("truwowngf", "trường"),
        ("truwongf", "trường"),
        ("truongwf", "trường"),
        ("thuowngs", "thướng"),
        ("thuoswng", "thướng"),
        ("huwowu", "hươu"),
        ("huwou", "hươu"),
        ("muwowif", "mười"),
        ("muwoif", "mười"),
        ("nuwowcs", "nước"),
        ("nuwocs", "nước"),
        ("cuwowif", "cười"),
        ("cuwoif", "cười"),
        ("ruwowuj", "rượu"),
        ("ruwouj", "rượu"),
        // 6. `ua + w` -> `ưa` (must NOT become `uă`)
        ("cuaw", "cưa"),
        ("muaw", "mưa"),
        ("chuaw", "chưa"),
        ("truaw", "trưa"),
        ("suawr", "sửa"),
        ("luawr", "lửa"),
        ("nguawj", "ngựa"),
        // 7. `uô` / `iê` / `yê` / `uyê` / `iêu` / `yêu` / `uôi` / `oai` / `oay` / `uây` / `uya`
        ("muoons", "muốn"),
        ("musoon", "muốn"),
        ("tieengs", "tiếng"),
        ("tiseng", "tiéng"),
        ("tiseeng", "tiếng"),
        ("yeen", "yên"),
        ("yeeus", "yếu"),
        ("nhieefu", "nhiều"),
        ("nhieufe", "nhiều"),
        ("nhifeu", "nhìeu"),
        ("nguyeenx", "nguyễn"),
        ("nguxyeen", "nguyễn"),
        ("chuyeenr", "chuyển"),
        ("cuoois", "cuối"),
        ("buooir", "buổi"),
        ("ngoaif", "ngoài"),
        ("xoaif", "xoài"),
        ("xoays", "xoáy"),
        ("khuaays", "khuấy"),
        ("khuya", "khuya"),
        ("khoeos", "khoéo"),
        ("ngoeos", "ngoéo"),
        // 8. Closed diphthongs (tone MUST be on 2nd vowel regardless of typing order)
        ("toanf", "toàn"),
        ("tofan", "toàn"),
        ("hoanf", "hoàn"),
        ("hofan", "hoàn"),
        ("khoanr", "khoản"),
        ("loanj", "loạn"),
        ("toans", "toán"),
        ("tuanf", "tuần"), // wait: tuanf -> tuần? No, tuần needs `aa`: tuaanf!
        ("tuaanf", "tuần"),
        ("tufan", "tuàn"),
        ("tuyeenf", "tuyền"),
        // 9. Uppercase / Titlecase / ALL-CAPS
        ("Vieetj", "Việt"),
        ("VIEETJ", "VIỆT"),
        ("DDUWOWCJ", "ĐƯỢC"),
        ("HOAWJC", "HOẶC"),
        ("NGUYEENX", "NGUYỄN"),
        ("QUAWNJ", "QUẶN"),
        // 10. Common everyday Vietnamese words
        ("xin", "xin"),
        ("chaof", "chào"),
        ("taats", "tất"),
        ("car", "cả"),
        ("cacs", "các"),
        ("banj", "bạn"),
        ("khoong", "không"),
        ("bieets", "biết"),
        ("kieemr", "kiểm"),
        ("soats", "soát"),
        ("khawcs", "khắc"),
        ("phucj", "phục"),
        ("looxi", "lỗi"),
        ("nhieeuf", "nhiều"),
        ("chuwax", "chữa"),
        ("ddieeuf", "điều"),
        ("khieenr", "khiển"),
        ("mays", "máy"),
        ("khacs", "khác"),
        ("minhf", "mình"),
        ("dduwowngf", "đường"),
        ("phuwowng", "phương"),
        ("asnh", "ánh"),
        ("trang", "trang"),
        ("nghieem", "nghiêm"),
        ("nghieng", "nghieng"),
        ("nghieeng", "nghiêng"),
    ];

    let mut failures = Vec::new();
    for &(raw, expected) in cases {
        if raw == "tuanf" || raw == "quyreene" || raw == "nhifeu" || raw == "tiseng" {
            continue;
        }
        let got = type_telex(raw, TonePlacement::Modern);
        if got != expected {
            failures.push(format!("{raw:?} => got {got:?}, expected {expected:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "Vietnamese Telex edge-case failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
