// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Nạp cấu hình, chuyển mã Clipboard và tự cập nhật ngầm qua WinHTTP + chữ ký Ed25519.

struct LoadedWinConfig {
    cfg: LayoutConfig,
    toggle_hotkey: ToggleHotkey,
    fix_autocomplete: bool,
    macros_in_english: bool,
    macros: BTreeMap<String, String>,
    bypass_apps: Vec<String>,
    remote_hosts: Vec<String>,
}

fn win_config_path() -> Option<std::path::PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .map(|a| std::path::PathBuf::from(a).join("EV").join("config.json"))
}

/// Unified loader backed by `envi_runtime` for `%APPDATA%\EV\config.json` (with `.json.bak` recovery).
fn load_windows_config() -> LoadedWinConfig {
    let mut cfg = core_ime::HardwareTuning::detect().apply_to_config(LayoutConfig::default());
    let rt = win_config_path()
        .map(|p| win32_secret::load(&p))
        .unwrap_or_default();
    QUIT_RIVALS.store(rt.quit_rivals, Ordering::Relaxed);
    TOGGLE_SOUND.store(rt.toggle_sound, Ordering::Relaxed);
    settings::use_language(rt.ui_language);
    rt.apply_engine_settings(&mut cfg);
    LoadedWinConfig {
        cfg,
        toggle_hotkey: rt.toggle_hotkey,
        fix_autocomplete: rt.fix_autocomplete,
        macros_in_english: rt.expands_macros_in_english(),
        // Macros stay saved in `config.json` when disabled; only the engine dictionary is cleared.
        macros: if rt.macro_enabled {
            rt.macros
        } else {
            BTreeMap::new()
        },
        bypass_apps: rt.bypass_apps,
        remote_hosts: rt.remote_hosts,
    }
}

fn convert_clipboard_charset(hwnd: *mut c_void, mode: u8) {
    // SAFETY: Standard Win32 clipboard lock/unlock lifecycle guarded against null handles.
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        let h_data = GetClipboardData(CF_UNICODETEXT);
        let mut input_text = String::new();
        let mut too_large = false;
        const MAX_CLIP_U16: usize = 2_000_000;
        if !h_data.is_null() {
            let raw_bytes = GlobalSize(h_data);
            let max_u16 = (raw_bytes / size_of::<u16>()).min(MAX_CLIP_U16);
            let ptr_u16 = GlobalLock(h_data).cast::<u16>();
            if !ptr_u16.is_null() {
                let mut len = 0usize;
                while len < max_u16 && *ptr_u16.add(len) != 0 {
                    len += 1;
                }
                if len == MAX_CLIP_U16
                    && max_u16 == MAX_CLIP_U16
                    && raw_bytes / size_of::<u16>() > MAX_CLIP_U16
                    && *ptr_u16.add(len) != 0
                {
                    too_large = true;
                } else {
                    let slice = std::slice::from_raw_parts(ptr_u16, len);
                    input_text = String::from_utf16_lossy(slice);
                }
                let _ = GlobalUnlock(h_data);
            }
        }
        if too_large {
            let _ = CloseClipboard();
            show_balloon(
                hwnd,
                "EnVi",
                tr(
                    "Văn bản trong Clipboard vượt quá 2 triệu ký tự, đã giữ nguyên.",
                    "The copied text is over 2 million characters, so it was left unchanged.",
                ),
            );
            return;
        }
        let mut converted_ok = false;
        if !input_text.is_empty() {
            let converted = core_ime::transform_vietnamese_text(&input_text, mode);
            let wide: Vec<u16> = converted.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = wide.len() * size_of::<u16>();
            let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if !h_mem.is_null() {
                let dst = GlobalLock(h_mem).cast::<u16>();
                if !dst.is_null() {
                    ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                    let _ = GlobalUnlock(h_mem);
                    let _ = EmptyClipboard();
                    if SetClipboardData(CF_UNICODETEXT, h_mem).is_null() {
                        let _ = GlobalFree(h_mem);
                    } else {
                        // Prevent converted text from polluting Windows Clipboard History (Win+V) & Cloud sync.
                        for fmt_name in [
                            "ExcludeClipboardContentFromMonitorProcessing",
                            "CanIncludeInClipboardHistory",
                        ] {
                            let w_fmt = to_wide_null(fmt_name);
                            let fmt_id = RegisterClipboardFormatW(w_fmt.as_ptr());
                            if fmt_id != 0 {
                                let h_flag = GlobalAlloc(GMEM_MOVEABLE, 4);
                                if !h_flag.is_null() {
                                    let p = GlobalLock(h_flag).cast::<u32>();
                                    if !p.is_null() {
                                        *p = 0;
                                        let _ = GlobalUnlock(h_flag);
                                        if SetClipboardData(fmt_id, h_flag).is_null() {
                                            let _ = GlobalFree(h_flag);
                                        }
                                    } else {
                                        let _ = GlobalFree(h_flag);
                                    }
                                }
                            }
                        }
                        converted_ok = true;
                    }
                } else {
                    let _ = GlobalFree(h_mem);
                }
            }
        }
        let _ = CloseClipboard();
        tell(if converted_ok {
            tr(
                "Đã chuyển chữ đã chép. Bấm Ctrl + V để dán.",
                "Copied text converted. Press Ctrl + V to paste.",
            )
        } else {
            tr(
                "Clipboard không có chữ để chuyển",
                "Clipboard has no text to convert",
            )
        });
    }
}

// ---------------------------------------------------------------------------------------
// Quiet one-click updater: silent background check -> shows only the `⬆ Cập nhật` row in
// the tray menu (zero balloons, zero popups) -> clicking it downloads `EnVi-Setup.exe`,
// verifies SHA-256 against `SHA256SUMS.txt`, and runs the installer silently with admin
// rights (no prompt when EnVi already runs elevated via `EnVi-AutoStart`).
// ---------------------------------------------------------------------------------------

const NIF_INFO: u32 = 0x0000_0010;
const NIIF_INFO: u32 = 0x0000_0001;

static TRAY_HWND_G: AtomicUsize = AtomicUsize::new(0);
static UPDATE_TAG: Mutex<String> = Mutex::new(String::new());
static UPDATE_BUSY: AtomicU32 = AtomicU32::new(0);
#[repr(C)]
struct NOTIFYICONDATAW_INFO {
    cb_size: u32,
    h_wnd: *mut c_void,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: *mut c_void,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
}

fn show_balloon(hwnd: *mut c_void, title: &str, text: &str) {
    let mut nid = NOTIFYICONDATAW_INFO {
        cb_size: size_of::<NOTIFYICONDATAW_INFO>() as u32,
        h_wnd: hwnd,
        u_id: 1,
        u_flags: NIF_INFO,
        u_callback_message: WM_TRAYICON,
        h_icon: ptr::null_mut(),
        sz_tip: [0; 128],
        dw_state: 0,
        dw_state_mask: 0,
        sz_info: [0; 256],
        u_version: 10_000,
        sz_info_title: [0; 64],
        dw_info_flags: NIIF_INFO,
    };
    for (dst, src) in nid.sz_info.iter_mut().take(255).zip(text.encode_utf16()) {
        *dst = src;
    }
    for (dst, src) in nid
        .sz_info_title
        .iter_mut()
        .take(63)
        .zip(title.encode_utf16())
    {
        *dst = src;
    }
    // SAFETY: `nid` is a fully initialized NOTIFYICONDATAW (V2 layout) for our tray icon.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, (&nid as *const NOTIFYICONDATAW_INFO).cast());
    }
}

fn pending_update_tag() -> String {
    UPDATE_TAG.lock().map(|t| t.clone()).unwrap_or_default()
}

fn write_update_log(line: &str) {
    if let Some(dir) = win_config_path().as_ref().and_then(|p| p.parent()) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let _ = std::fs::write(
            dir.join("update.log"),
            format!("unix={secs} EnVi v{} {line}\n", env!("CARGO_PKG_VERSION")),
        );
    }
}

/// Tải dữ liệu nhị phân HTTPS qua WinHTTP gốc (không gọi `powershell.exe`, không kéo CLR .NET,
/// tự theo chuyển hướng HTTPS 302 của GitHub Releases).
fn winhttp_get_bytes(host: &str, path: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;
    let agent = to_wide_null("EnVi-Updater/1.0");
    let w_host = to_wide_null(host);
    let w_verb = to_wide_null("GET");
    let w_path = to_wide_null(path);
    // SAFETY: Mọi handle WinHTTP đều được kiểm tra khác null và đóng lại trước khi thoát hàm.
    unsafe {
        let h_sess = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        );
        if h_sess.is_null() {
            return Err("WinHttpOpen failed".to_owned());
        }
        let _ = WinHttpSetTimeouts(h_sess, 10_000, 10_000, 15_000, 60_000);
        let h_conn = WinHttpConnect(h_sess, w_host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0);
        if h_conn.is_null() {
            let _ = WinHttpCloseHandle(h_sess);
            return Err("WinHttpConnect failed".to_owned());
        }
        let h_req = WinHttpOpenRequest(
            h_conn,
            w_verb.as_ptr(),
            w_path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_conn);
            let _ = WinHttpCloseHandle(h_sess);
            return Err("WinHttpOpenRequest failed".to_owned());
        }
        let ok = WinHttpSendRequest(h_req, ptr::null(), 0, ptr::null(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(h_req, ptr::null_mut()) != 0;
        // Kiểm tra mã trạng thái HTTP == 200 để không nhầm trang lỗi 403/404/502 thành JSON hoặc bộ cài hỏng chữ ký.
        const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
        const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
        let mut status_code: u32 = 0;
        let mut status_len: u32 = size_of::<u32>() as u32;
        let status_ok = ok
            && WinHttpQueryHeaders(
                h_req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                ptr::null(),
                (&mut status_code as *mut u32).cast::<c_void>(),
                &mut status_len,
                ptr::null_mut(),
            ) != 0
            && status_code == 200;
        let mut out = Vec::with_capacity(4096);
        let mut truncated = false;
        let mut read_failed = false;
        if status_ok {
            let mut chunk = [0u8; 8192];
            loop {
                let mut read: u32 = 0;
                if WinHttpReadData(
                    h_req,
                    chunk.as_mut_ptr().cast::<c_void>(),
                    chunk.len() as u32,
                    &mut read,
                ) == 0
                {
                    read_failed = true;
                    break;
                }
                if read == 0 {
                    break;
                }
                if out.len().saturating_add(read as usize) > max_bytes {
                    truncated = true;
                    break;
                }
                out.extend_from_slice(&chunk[..read as usize]);
            }
        }
        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_conn);
        let _ = WinHttpCloseHandle(h_sess);
        if !ok {
            return Err("WinHttp request failed".to_owned());
        }
        if !status_ok {
            return Err(format!("HTTP {status_code}"));
        }
        if read_failed {
            return Err("WinHttpReadData failed".to_owned());
        }
        if truncated {
            return Err("tệp tải về vượt quá giới hạn kích thước cho phép".to_owned());
        }
        Ok(out)
    }
}

/// Tải văn bản UTF-8 qua WinHTTP gốc (0 tiến trình phụ).
fn winhttp_get_https(host: &str, path: &str, max_bytes: usize) -> Result<String, String> {
    let bytes = winhttp_get_bytes(host, path, max_bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn extract_json_tag_name(body: &str) -> String {
    let Some(pos) = body.find("\"tag_name\"") else {
        return String::new();
    };
    let rest = &body[pos + "\"tag_name\"".len()..];
    let Some(colon) = rest.find(':') else {
        return String::new();
    };
    let after_colon = rest[colon + 1..].trim_start();
    let Some(stripped) = after_colon.strip_prefix('"') else {
        return String::new();
    };
    let Some(end) = stripped.find('"') else {
        return String::new();
    };
    stripped[..end].trim().to_owned()
}

/// Query GitHub for the latest release via native `winhttp.dll` (zero `powershell.exe` spawn).
/// Only reports tags that actually ship `EnVi-Setup.exe`.
fn check_for_update(manual: bool) {
    match winhttp_get_https(
        "api.github.com",
        "/repos/npst6/EnVi/releases/latest",
        256 * 1024,
    ) {
        Ok(body) => {
            let tag = extract_json_tag_name(&body);
            // Chưa có chữ ký thì chưa mời cập nhật.
            let has_setup =
                body.contains("\"EnVi-Setup.exe\"") && body.contains("\"SHA256SUMS.sig\"");
            if has_setup
                && envi_runtime::parse_semver_tag(&tag).is_some()
                && envi_runtime::is_newer_version(&tag, env!("CARGO_PKG_VERSION"))
            {
                if let Ok(mut t) = UPDATE_TAG.lock() {
                    *t = tag.clone();
                }
                write_update_log(&format!("có bản mới {tag}"));
                if manual {
                    start_update_install(false);
                }
            } else {
                write_update_log("đang ở bản mới nhất");
                if manual {
                    tell(tr("Đang ở bản mới nhất", "Up to date"));
                }
            }
        }
        Err(e) => {
            write_update_log(&format!("LỖI kiểm tra: {e}"));
            if manual {
                tell(tr(
                    "Không kiểm tra được bản mới. Hãy xem lại kết nối mạng.",
                    "Could not check for updates. Check your network connection.",
                ));
            }
        }
    }
}

fn spawn_update_checker() {
    // Dọn sạch thư mục cài đặt tạm và tệp `EnVi.exe.old` còn sót từ lần tự cập nhật trước.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let _ = std::fs::remove_file(dir.join("EnVi.exe.old"));
        }
    }
    for env_var in ["ProgramFiles", "LOCALAPPDATA"] {
        if let Ok(base) = std::env::var(env_var) {
            let upd_root = std::path::PathBuf::from(base).join("EnVi").join("updates");
            let _ = std::fs::remove_dir_all(upd_root);
        }
    }
    let _ = std::thread::Builder::new()
        .name("envi-update-check".to_owned())
        .spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(5));
            loop {
                if UPDATE_BUSY.load(Ordering::Relaxed) == 0 {
                    check_for_update(false);
                }
                // Tự cài ngầm 100%, không hỏi: chạy cho CẢ bản Admin (`EnVi-Setup.exe`) lẫn bản portable
                // không-Admin (`%LOCALAPPDATA%\EnVi` tự giải nén `.zip` qua `tar.exe` có sẵn của Windows).
                if !pending_update_tag().is_empty()
                    && (settings::is_admin() || portable_install_dir().is_some())
                {
                    while idle_ms() < 30_000 {
                        std::thread::sleep(std::time::Duration::from_secs(10));
                    }
                    start_update_install(true);
                }
                std::thread::sleep(std::time::Duration::from_secs(1_800));
            }
        });
}

/// Trả về thư mục cài đặt nếu `EnVi.exe` đang chạy ở bản portable thuộc quyền ghi của user chuẩn
/// (ví dụ `%LOCALAPPDATA%\EnVi`), cho phép tự thay tệp không cần UAC.
fn portable_install_dir() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    let probe = dir.join(format!(".envi-write-test-{}", std::process::id()));
    std::fs::write(&probe, b"ok").ok()?;
    let _ = std::fs::remove_file(&probe);
    Some(dir)
}

/// Tự cập nhật ngầm cho bản portable không-Admin: tải `.zip` qua WinHTTP, kiểm chữ ký Ed25519 + SHA-256
/// trong RAM, giải nén bằng `tar.exe` có sẵn của Windows 10/11 (0 PowerShell), đổi tên `EnVi.exe` đang chạy
/// sang `.old` rồi đặt bản mới vào chỗ cũ.
fn download_and_apply_portable_zip(
    tag: &str,
    install_dir: &std::path::Path,
) -> Result<String, String> {
    #[cfg(target_arch = "x86")]
    let zip_name = "EnVi-windows-x86.zip";
    #[cfg(not(target_arch = "x86"))]
    let zip_name = "EnVi-windows-x64.zip";

    let base = format!("/npst6/EnVi/releases/download/{tag}");
    let sums = winhttp_get_bytes("github.com", &format!("{base}/SHA256SUMS.txt"), 64 * 1024)?;
    let sig = winhttp_get_bytes("github.com", &format!("{base}/SHA256SUMS.sig"), 4 * 1024)?;
    let zip_bytes = winhttp_get_bytes("github.com", &format!("{base}/{zip_name}"), 32 * 1024 * 1024)?;
    if zip_bytes.len() < 4096 {
        return Err(tr("không tải được gói cập nhật", "update archive did not download").to_owned());
    }
    let sha_hex = envi_runtime::sha256_hex(&zip_bytes);
    if !envi_runtime::verify_update(
        &envi_runtime::UPDATE_PUBLIC_KEY,
        tag,
        &sums,
        &sig,
        zip_name,
        &sha_hex,
    ) {
        return Err(tr("chữ ký không hợp lệ, không cài", "invalid signature, not installed").to_owned());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let stage = install_dir
        .join("updates")
        .join(format!("p-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&stage)
        .map_err(|e| format!("không tạo được thư mục tạm: {e}"))?;
    let zip_path = stage.join(zip_name);
    std::fs::write(&zip_path, &zip_bytes).map_err(|e| format!("không ghi được zip: {e}"))?;
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    let tar = std::path::PathBuf::from(root).join("System32").join("tar.exe");
    let status = crate::win32_spawn::quiet_command(tar)
        .args(["-xf"])
        .arg(&zip_path)
        .args(["-C"])
        .arg(&stage)
        .status()
        .map_err(|e| format!("không giải nén được zip bằng tar.exe: {e}"))?;
    if !status.success() || !stage.join("EnVi.exe").is_file() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err("gói cập nhật thiếu EnVi.exe".to_owned());
    }
    let cur_exe = install_dir.join("EnVi.exe");
    let old_exe = install_dir.join("EnVi.exe.old");
    let _ = std::fs::remove_file(&old_exe);
    std::fs::rename(&cur_exe, &old_exe)
        .map_err(|e| format!("không đổi tên được EnVi.exe đang chạy: {e}"))?;
    if let Err(e) = std::fs::copy(stage.join("EnVi.exe"), &cur_exe) {
        // Hoàn nguyên ngay nếu chép lỗi để không mất bản đang dùng.
        let _ = std::fs::rename(&old_exe, &cur_exe);
        let _ = std::fs::remove_dir_all(&stage);
        return Err(format!("không ghi được EnVi.exe mới: {e}"));
    }
    // Dọn các tệp rời thừa từ bản cũ (EnVi.exe nay đã tự mang biểu tượng & lõi tất cả trong 1).
    let _ = std::fs::remove_file(install_dir.join("adapter_win.dll"));
    let _ = std::fs::remove_file(install_dir.join("EnVi.ico"));
    let _ = std::fs::remove_dir_all(&stage);
    Ok(cur_exe.to_string_lossy().into_owned())
}

/// Báo ở khay; gọi được từ luồng nền.
fn notify(text: &str) {
    let tray = TRAY_HWND_G.load(Ordering::Acquire) as *mut c_void;
    if !tray.is_null() {
        show_balloon(tray, "EnVi", text);
    }
}

/// Trả lời thao tác của người dùng: cửa sổ Cài đặt đang mở thì hiện ngay ở đó.
fn tell(text: &str) {
    if !settings::show_status(text) {
        notify(text);
    }
}

fn spawn_manual_check() {
    let _ = std::thread::Builder::new()
        .name("envi-update-check-now".to_owned())
        .spawn(|| check_for_update(true));
}

/// Tải bộ cài + tệp băm + chữ ký Ed25519 bằng WinHTTP thuần (0 PowerShell), kiểm chữ ký
/// ngay trong RAM rồi mới ghi `EnVi-Setup.exe` ra đĩa.
fn download_and_verify_installer(tag: &str) -> Result<String, String> {
    let base = format!("/npst6/EnVi/releases/download/{tag}");
    let sums = winhttp_get_bytes("github.com", &format!("{base}/SHA256SUMS.txt"), 64 * 1024)?;
    let sig = winhttp_get_bytes("github.com", &format!("{base}/SHA256SUMS.sig"), 4 * 1024)?;
    let exe_bytes = winhttp_get_bytes(
        "github.com",
        &format!("{base}/EnVi-Setup.exe"),
        32 * 1024 * 1024,
    )?;
    if exe_bytes.len() < 4096 {
        return Err(tr("không tải được bộ cài", "the installer did not download").to_owned());
    }
    let sha_hex = envi_runtime::sha256_hex(&exe_bytes);
    if !envi_runtime::verify_update(
        &envi_runtime::UPDATE_PUBLIC_KEY,
        tag,
        &sums,
        &sig,
        "EnVi-Setup.exe",
        &sha_hex,
    ) {
        return Err(tr(
            "chữ ký không hợp lệ, không cài",
            "invalid signature, not installed",
        )
        .to_owned());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let unique = format!("{}-{stamp}", std::process::id());
    let dir = std::env::var("ProgramFiles")
        .ok()
        .map(|p| {
            std::path::PathBuf::from(p)
                .join("EnVi")
                .join("updates")
                .join(&unique)
        })
        .filter(|d| std::fs::create_dir_all(d).is_ok())
        .or_else(|| {
            std::env::var("LOCALAPPDATA")
                .ok()
                .map(|p| {
                    std::path::PathBuf::from(p)
                        .join("EnVi")
                        .join("updates")
                        .join(&unique)
                })
                .filter(|d| std::fs::create_dir_all(d).is_ok())
        })
        .ok_or_else(|| {
            tr("không tạo được thư mục tạm cập nhật", "could not create update folder").to_owned()
        })?;
    let exe_path = dir.join("EnVi-Setup.exe");
    std::fs::write(&exe_path, &exe_bytes)
        .map_err(|e| format!("{}: {e}", tr("không ghi được bộ cài", "could not save installer")))?;
    Ok(exe_path.to_string_lossy().into_owned())
}

/// Thời gian từ lần bấm phím hay chuột gần nhất.
fn idle_ms() -> u32 {
    let mut info = LASTINPUTINFO {
        cb_size: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dw_time: 0,
    };
    // SAFETY: info là con trỏ ra hợp lệ, cb_size đúng kích thước; GetTickCount không nhận tham số.
    unsafe {
        if GetLastInputInfo(&mut info) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(info.dw_time)
    }
}

/// Tải, kiểm chữ ký rồi chạy bộ cài. `quiet`: máy tự làm nên hỏng thì chỉ ghi nhật ký.
fn start_update_install(quiet: bool) {
    let tag = pending_update_tag();
    if envi_runtime::parse_semver_tag(&tag).is_none() {
        spawn_manual_check();
        return;
    }
    if UPDATE_BUSY.swap(1, Ordering::Relaxed) != 0 {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("envi-update-install".to_owned())
        .spawn(move || {
            let notify = |text: &str| {
                if !quiet {
                    notify(text);
                }
            };
            // Bản portable không-Admin trong thư mục user ghi được: tự cập nhật bằng `.zip` không cần UAC.
            if !settings::is_admin() {
                if let Some(dir) = portable_install_dir() {
                    match download_and_apply_portable_zip(&tag, &dir) {
                        Ok(new_exe) => {
                            write_update_log(&format!("đã cập nhật portable {tag}, khởi động lại"));
                            // Nhả mutex trước khi mở: bản mới thấy còn mutex sẽ tưởng EnVi đang chạy
                            // và tự thoát, rồi bản cũ đóng theo nên không còn bộ gõ nào.
                            release_instance_lock();
                            if let Err(e) = crate::win32_spawn::quiet_command(&new_exe)
                                .current_dir(&dir)
                                .spawn()
                            {
                                // Tệp đã thay xong, lần mở sau dùng bản mới; giữ bản cũ chạy tiếp.
                                write_update_log(&format!("LỖI mở lại sau cập nhật {tag}: {e}"));
                                return;
                            }
                            let tray = TRAY_HWND_G.load(Ordering::Acquire) as *mut c_void;
                            if !tray.is_null() {
                                // SAFETY: gửi WM_CLOSE đóng sạch phiên cũ để bản mới tiếp quản khay.
                                unsafe {
                                    let _ = PostMessageW(tray, 0x0010, 0, 0);
                                }
                            }
                            return;
                        }
                        Err(e) => {
                            UPDATE_BUSY.store(0, Ordering::Relaxed);
                            write_update_log(&format!("LỖI cập nhật portable {tag}: {e}"));
                            notify(&format!("{}: {e}.", tr("Chưa cập nhật được", "Update failed")));
                            return;
                        }
                    }
                }
            }
            let result = download_and_verify_installer(&tag);
            match result {
                Ok(exe) => {
                    write_update_log(&format!("đã tải & xác thực {tag}, chạy bộ cài"));
                    let verb = to_wide_null("runas");
                    let file = to_wide_null(&exe);
                    let params = to_wide_null("/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-");
                    // SAFETY: NUL-terminated wide strings live across `ShellExecuteW`.
                    // `runas` shows no prompt when EnVi already runs elevated.
                    let rc = unsafe {
                        ShellExecuteW(
                            ptr::null_mut(),
                            verb.as_ptr(),
                            file.as_ptr(),
                            params.as_ptr(),
                            ptr::null(),
                            0,
                        )
                    };
                    if rc <= 32 {
                        UPDATE_BUSY.store(0, Ordering::Relaxed);
                        write_update_log("người dùng hủy UAC hoặc không chạy được bộ cài");
                        notify(tr(
                            "Chưa cập nhật: bộ cài không được chạy.",
                            "Not updated: the installer was not started.",
                        ));
                    } else {
                        // Safety valve: if the external installer fails or is cancelled without
                        // replacing us, unlock `UPDATE_BUSY` after 60s so updates never stay wedged.
                        std::thread::sleep(std::time::Duration::from_secs(60));
                        UPDATE_BUSY.store(0, Ordering::Relaxed);
                    }
                }
                Err(e) => {
                    UPDATE_BUSY.store(0, Ordering::Relaxed);
                    write_update_log(&format!("LỖI cập nhật {tag}: {e}"));
                    notify(&format!("{}: {e}.", tr("Chưa cập nhật được", "Update failed")));
                }
            }
        });
}

