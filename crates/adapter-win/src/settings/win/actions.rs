// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

//! Biến thao tác thành thay đổi cài đặt hoặc lệnh gửi cho khay.

use std::path::{Path, PathBuf};
use std::ptr;

use envi_runtime::EnViRuntimeConfig;

use super::ffi::*;
use super::state::{self, with};
use super::{canvas, system, to_tray, window, WM_STARTUP};
use crate::settings::macro_file;
use crate::settings::model::{Action, Choice, Field, Item, Page, Toggle};
use crate::settings::text::{current, tr};
use crate::win32_secret;

/// Lệnh của khay (`win32_tray.rs`).
const TRAY_ELEVATE: usize = 1007;
const TRAY_RELOAD: usize = 1008;
const TRAY_TO_TCVN3: usize = 1010;
const TRAY_TO_UNICODE: usize = 1011;
const TRAY_TO_VNI: usize = 1012;
const TRAY_CHECK_UPDATE: usize = 1016;
const TRAY_TOGGLE_ALL: usize = 1025;
const TRAY_SAVE_TYPING: usize = 1026;

fn config_path() -> Option<PathBuf> {
    let roaming = std::env::var_os("APPDATA")?;
    Some(Path::new(&roaming).join("EV").join("config.json"))
}

pub fn load() -> EnViRuntimeConfig {
    config_path().map_or_else(EnViRuntimeConfig::default, |p| win32_secret::load(&p))
}

/// Đổi đúng một thứ rồi lưu ngay. Luôn đọc bản mới nhất trên đĩa trước, vì khay cũng lưu vào
/// cùng tệp: ghi đè bằng bản cũ trong cửa sổ sẽ làm mất kiểu gõ vừa đổi ở khay.
fn change(edit: impl FnOnce(&mut EnViRuntimeConfig)) {
    let mut cfg = load();
    edit(&mut cfg);
    let saved = config_path().is_some_and(|path| win32_secret::save(&path, &cfg).is_ok());
    if !saved {
        toast(tr("Không lưu được cài đặt", "Could not save settings"));
        return;
    }
    let looks = (cfg.appearance, cfg.ui_language);
    let before = with(|st| {
        let before = (st.view.cfg.appearance, st.view.cfg.ui_language);
        st.adopt(cfg);
        st.list_running();
        before
    });
    if before != Some(looks) {
        refresh_looks();
    }
    state::relayout();
    to_tray(TRAY_RELOAD);
}

/// Đọc lại từ đĩa: khay hoặc bản EnVi khác có thể vừa đổi cài đặt.
pub fn reload() {
    let cfg = load();
    with(|st| {
        st.adopt(cfg);
        st.list_running();
    });
    refresh_looks();
    state::relayout();
}

/// Màu và ngôn ngữ theo cài đặt hiện có, kể cả thanh tiêu đề.
pub fn refresh_looks() {
    if let Some(language) = with(|st| st.view.cfg.ui_language) {
        system::use_language(language);
    }
    let title = wide(tr("Cài đặt EnVi", "EnVi Settings"));
    // SAFETY: HWND của cửa sổ này (hoặc rỗng), chuỗi kết thúc bằng 0.
    unsafe {
        let _ = SetWindowTextW(window(), title.as_ptr());
    }
    state::dress();
}

pub fn toast(text: &str) {
    const SHOWN_MS: u32 = 2_400;
    with(|st| st.toast = Some(text.to_owned()));
    // SAFETY: đồng hồ của chính cửa sổ này; đặt lại thì đếm từ đầu.
    unsafe {
        let _ = SetTimer(window(), state::TOAST_TIMER, SHOWN_MS, None);
    }
    state::render();
}

pub fn go(page: Page) {
    let changed = with(|st| {
        let changed = st.page != page;
        if changed {
            st.show_page(page);
        }
        changed
    });
    if changed == Some(true) {
        state::relayout();
    }
}

/// Điều khiển vừa nhận tiêu điểm: mũi tên trong nhóm chọn luôn mục đó, như nút tròn của Windows.
pub fn focused(id: u16) {
    let keyboard = with(|st| {
        st.focus = id;
        st.keyboard
    });
    if let Some(page) = Page::from_id(id) {
        go(page);
    } else if let Some((choice, index)) = Choice::segment_from_id(id) {
        choose(choice, index);
    } else if let Some(Item::Macro(index)) = Item::from_id(id) {
        select(index);
    }
    if keyboard == Some(true) {
        state::reveal(id);
    }
    state::render();
}

pub fn run(id: u16) {
    if let Some(page) = Page::from_id(id) {
        go(page);
    } else if let Some(toggle) = Toggle::from_id(id) {
        flip(toggle);
    } else if let Some((choice, index)) = Choice::segment_from_id(id) {
        choose(choice, index);
    } else if let Some(choice) = Choice::dropdown_from_id(id) {
        drop_down(choice);
    } else if let Some(action) = Action::from_id(id) {
        act(action);
    } else if let Some(item) = Item::from_id(id) {
        match item {
            Item::Macro(index) => select(index),
            Item::RemoveApp(index) => {
                change(|cfg| remove_at(&mut cfg.bypass_apps, index));
            }
            Item::RemoveHost(index) => {
                change(|cfg| remove_at(&mut cfg.remote_hosts, index));
            }
        }
    }
}

fn remove_at(list: &mut Vec<String>, index: usize) {
    if index < list.len() {
        let _ = list.remove(index);
    }
}

/// Enter: trong ô nhập thì thêm mục, trên nút thì bấm nút đó.
pub fn enter() {
    let id = with(|st| st.focus).unwrap_or(0);
    let add = Field::ALL.into_iter().find(|f| f.id() == id);
    match add {
        Some(Field::Host) => act(Action::AddHost),
        Some(Field::MacroKey | Field::MacroValue) => act(Action::AddMacro),
        None => run(id),
    }
}

/// Phím Delete trên một hàng.
pub fn delete_focused() -> bool {
    let id = with(|st| st.focus).unwrap_or(0);
    match Item::from_id(id) {
        Some(Item::Macro(_)) => act(Action::DeleteMacro),
        Some(_) => run(id),
        None => return false,
    }
    true
}

fn select(index: usize) {
    let changed = with(|st| st.view.selected_macro.replace(index) != Some(index));
    if changed == Some(true) {
        state::relayout();
    }
}

fn flip(toggle: Toggle) {
    let on = !with(|st| toggle.get(&st.view.cfg)).unwrap_or(false);
    match toggle {
        // Khay giữ trạng thái thật và báo lại qua `show_enabled`.
        Toggle::Enabled => to_tray(TRAY_TOGGLE_ALL),
        Toggle::LaunchAtLogin => {
            with(|st| st.startup = Some(on));
            change(|cfg| cfg.launch_at_login = on);
            ask_startup(Some(on));
        }
        _ => change(|cfg| toggle.set(cfg, on)),
    }
}

/// Hỏi (hoặc đổi) tự khởi động ở luồng nền vì mất vài chục mili giây.
pub fn ask_startup(set: Option<bool>) {
    let hwnd = window() as usize;
    let _ = std::thread::Builder::new()
        .name("envi-startup".to_owned())
        .spawn(move || {
            let on = match set {
                Some(on) => crate::win32_startup::set(on),
                None => crate::win32_startup::is_on(),
            };
            let refused = set.is_some_and(|wanted| wanted != on);
            // SAFETY: PostMessageW gọi được từ mọi luồng; cửa sổ đã đóng thì chỉ trả lỗi.
            unsafe {
                let _ = PostMessageW(
                    hwnd as Handle,
                    WM_STARTUP,
                    usize::from(on),
                    isize::from(refused),
                );
            }
        });
}

/// Trạng thái thật vừa hỏi xong.
pub fn startup_answered(on: bool, refused: bool) {
    let shown = with(|st| {
        st.startup = Some(on);
        let mut cfg = st.view.cfg.clone();
        let shown = cfg.launch_at_login;
        cfg.launch_at_login = on;
        st.adopt(cfg);
        shown
    });
    if refused {
        change(|cfg| cfg.launch_at_login = on);
        toast(tr(
            "Cần quyền quản trị để đổi mục này",
            "Administrator permission is needed to change this",
        ));
    } else if shown != Some(on) {
        state::relayout();
    }
}

fn choose(choice: Choice, index: usize) {
    if with(|st| choice.get(&st.view.cfg)) != Some(index) {
        change(|cfg| choice.set(cfg, index));
    }
}

fn drop_down(choice: Choice) {
    let Some((rect, scale, scrolled, items, now)) = with(|st| {
        let widget = st.layout.widgets.iter().find(|w| w.id == choice.id())?;
        let (items, now): (Vec<String>, _) = if choice == Choice::RunningApp {
            (st.view.running.clone(), st.view.picked)
        } else {
            let options = choice.options().iter();
            (
                options.map(|o| o.get(current()).to_owned()).collect(),
                choice.get(&st.view.cfg),
            )
        };
        Some((widget.rect, st.scale, st.scrolled(), items, now))
    })
    .flatten() else {
        return;
    };
    if let Some(index) = popup(&items, now, &canvas::to_pixels(rect, scale, scrolled)) {
        if choice == Choice::RunningApp {
            with(|st| st.view.picked = index);
            state::relayout();
        } else {
            choose(choice, index);
        }
    }
}

/// Menu chuẩn của Windows: dùng được ngay bằng bàn phím và trình đọc màn hình.
fn popup(items: &[String], now: usize, under: &RECT) -> Option<usize> {
    const MF_CHECKED: u32 = 8;
    const TPM_RETURNCMD_NONOTIFY: u32 = 0x0180;
    let hwnd = window();
    // SAFETY: menu tạo và hủy ngay tại đây; chuỗi được Windows chép khi thêm mục.
    let picked = unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for (i, item) in items.iter().enumerate() {
            let text = wide(&item.replace('&', "&&"));
            let flags = if i == now { MF_CHECKED } else { 0 };
            let _ = AppendMenuW(menu, flags, i + 1, text.as_ptr());
        }
        let mut corner = POINT {
            x: under.left,
            y: under.bottom + 2,
        };
        let _ = MapWindowPoints(hwnd, ptr::null_mut(), &mut corner, 1);
        let picked = TrackPopupMenu(
            menu,
            TPM_RETURNCMD_NONOTIFY,
            corner.x,
            corner.y,
            0,
            hwnd,
            ptr::null(),
        );
        let _ = DestroyMenu(menu);
        picked
    };
    usize::try_from(picked).ok()?.checked_sub(1)
}

fn act(action: Action) {
    match action {
        Action::ImportMacros => import_macros(),
        Action::ExportMacros => export_macros(),
        Action::DeleteMacro => delete_macro(),
        Action::AddMacro => add_macro(),
        Action::AddApp => {
            let picked = with(|st| st.running.get(st.view.picked).map(|a| a.exe.clone()));
            if let Some(exe) = picked.flatten() {
                change(|cfg| add_once(&mut cfg.bypass_apps, exe));
            }
        }
        Action::AddHost => {
            let host = state::read_field(Field::Host);
            if host.is_empty() {
                toast(tr("Nhập tên máy trước", "Enter a computer name first"));
            } else {
                change(|cfg| add_once(&mut cfg.remote_hosts, host));
                state::clear_fields(&[Field::Host]);
            }
        }
        Action::Elevate => to_tray(TRAY_ELEVATE),
        Action::CheckUpdates => {
            toast(tr("Đang kiểm tra…", "Checking…"));
            to_tray(TRAY_CHECK_UPDATE);
        }
        Action::ToTcvn3 => to_tray(TRAY_TO_TCVN3),
        Action::ToUnicode => to_tray(TRAY_TO_UNICODE),
        Action::ToVni => to_tray(TRAY_TO_VNI),
        Action::SaveTyping => to_tray(TRAY_SAVE_TYPING),
    }
}

fn add_once(list: &mut Vec<String>, item: String) {
    if !list.iter().any(|old| old.eq_ignore_ascii_case(&item)) {
        list.push(item);
    }
}

fn add_macro() {
    let key = state::read_field(Field::MacroKey);
    let value = state::read_field(Field::MacroValue);
    if key.is_empty() || value.is_empty() {
        toast(tr(
            "Nhập đủ từ tắt và nội dung",
            "Enter both the shortcut and its text",
        ));
    } else if key.contains(char::is_whitespace) {
        // Phím cách là lúc bung chữ, nên từ tắt có dấu cách không bao giờ chạy.
        toast(tr(
            "Từ tắt không được có dấu cách",
            "A shortcut cannot contain spaces",
        ));
    } else {
        change(|cfg| {
            let _ = cfg.macros.insert(key, value);
        });
        state::clear_fields(&[Field::MacroKey, Field::MacroValue]);
    }
}

fn delete_macro() {
    // Xóa theo từ chứ không theo số thứ tự: tệp trên đĩa có thể vừa khác đi.
    let key = with(|st| {
        let index = st.view.selected_macro?;
        st.view.cfg.macros.keys().nth(index).cloned()
    });
    if let Some(key) = key.flatten() {
        change(|cfg| {
            let _ = cfg.macros.remove(&key);
        });
    }
}

fn import_macros() {
    let Some(path) = pick_file(false) else {
        return;
    };
    let small = std::fs::metadata(&path).is_ok_and(|m| m.len() <= macro_file::MAX_BYTES);
    let text = if small {
        std::fs::read_to_string(&path).ok()
    } else {
        None
    };
    let Some(text) = text else {
        toast(tr(
            "Không đọc được tệp (cần tệp chữ UTF-8, dưới 1 MB)",
            "Could not read the file (UTF-8 text under 1 MB)",
        ));
        return;
    };
    let macros = macro_file::parse(&text);
    let count = macros.len();
    if count == 0 {
        toast(tr(
            "Tệp không có dòng nào dạng từ tắt:nội dung",
            "No shortcut:text lines found",
        ));
        return;
    }
    change(|cfg| macro_file::merge(&mut cfg.macros, macros));
    toast(&if crate::settings::english() {
        format!("Imported {count} macros")
    } else {
        format!("Đã nhập {count} từ gõ tắt")
    });
}

fn export_macros() {
    let macros = load().macros;
    let Some(path) = pick_file(true) else {
        return;
    };
    let several_lines = macros.values().any(|v| v.trim_end().contains('\n'));
    let text = if std::fs::write(&path, macro_file::format(&macros)).is_err() {
        tr("Không ghi được tệp", "Could not write the file")
    } else if several_lines {
        tr(
            "Đã xuất; mục nhiều dòng được ghép thành một dòng",
            "Exported; entries with several lines were joined into one",
        )
    } else {
        tr("Đã xuất từ gõ tắt", "Macros exported")
    };
    toast(text);
}

fn pick_file(save: bool) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    const NO_CHANGE_DIR: u32 = 0x0008;
    const OVERWRITE_PROMPT: u32 = 0x0002;
    const HIDE_READONLY: u32 = 0x0004;
    const PATH_AND_FILE_EXIST: u32 = 0x1800;
    let mut name = [0u16; 1024];
    if save {
        for (slot, unit) in name.iter_mut().zip("envi-go-tat.txt".encode_utf16()) {
            *slot = unit;
        }
    }
    // Hai chuỗi mỗi loại tệp, cả danh sách kết thúc bằng hai số 0.
    let filter = wide(tr(
        "Tệp chữ (*.txt)\0*.txt\0Mọi tệp\0*.*\0",
        "Text files (*.txt)\0*.txt\0All files\0*.*\0",
    ));
    let extension = wide("txt");
    let mut options = OPENFILENAMEW {
        size: std::mem::size_of::<OPENFILENAMEW>() as u32,
        owner: window(),
        instance: ptr::null_mut(),
        filter: filter.as_ptr(),
        custom_filter: ptr::null_mut(),
        max_custom: 0,
        filter_index: 1,
        file: name.as_mut_ptr(),
        max_file: name.len() as u32,
        file_title: ptr::null_mut(),
        max_title: 0,
        initial_dir: ptr::null(),
        title: ptr::null(),
        flags: NO_CHANGE_DIR
            | HIDE_READONLY
            | if save {
                OVERWRITE_PROMPT
            } else {
                PATH_AND_FILE_EXIST
            },
        file_offset: 0,
        file_extension: 0,
        default_ext: extension.as_ptr(),
        custom_data: 0,
        hook: ptr::null(),
        template: ptr::null(),
        reserved: ptr::null_mut(),
        reserved2: 0,
        flags_ex: 0,
    };
    // SAFETY: mọi con trỏ trong `options` trỏ tới biến còn sống; `max_file` đúng bằng bộ đệm.
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut options)
        } else {
            GetOpenFileNameW(&mut options)
        }
    };
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    (ok != 0 && end > 0).then(|| std::ffi::OsString::from_wide(&name[..end]).into())
}
