---
name: envi-ime-qa
description: Auto-run when editing Vietnamese typing rules, Smart Restore, Autocorrect, dictionaries, OS hooks (macOS/Windows/Linux/Android/iOS), or EnVi Settings UI to prevent regressions.
---

# EnVi Vietnamese Phonology, Anti-Conflict & Cross-Platform QA

## Khi nào kích hoạt

Khi sửa `crates/core-ime/**`, `crates/adapter-*/**`, `macos/EnViMenuBarApp/**`, `packaging/**`, hoặc `docs/index.html`.

## Bộ kiểm bất biến theo từng tầng

### 1. Lõi Tiếng Việt (`core-ime`)

- **Gõ tự do toàn bộ cụm nguyên âm**: luôn kiểm `uuw/luuw/cuuws/cuusw/tuuwj/cuuwf/uu7` (`ưu`), `dduocwj`/`dduoww` (`ươ`), `huouw`/`ruoujw` (`ươu`), `giuawx` (`giữa`), `quawnj`/`quýt`/`quỳnh`/`quỵu`, `sooocs`/`gooongf`, VNI `66/77/88`.
- **Chính tả `autocorrect`**: giữ đúng kiểu hoa/thường (`Gế` → `Ghế`, `GẾ` → `GHẾ`, `cế` → `kế`, `kó` → `có`), luôn post-check qua `is_valid_vietnamese_syllable`.
- **Chuyển mã & Từ điển**: hỗ trợ chuẩn hóa NFD → NFC, đủ chữ HOA TCVN3 & 134 ký tự VNI; giữ tổng `en_dict.bin + vn_dict.bin <= 300 KB` và `envi_wasm.wasm <= 450 KB`.

### 2. macOS (`adapter-mac` + `EnViMenuBarApp`)

- **0µs `usleep`** trong callback `CGEventTap` + watchdog `0.5s` + `TapStateSnapshot` khóa riêng chống data race.
- Cache `IsSecureEventInputEnabled()` 100ms bằng atomic không khóa; kích hoạt `HardwareTuning::detect()`.
- Tự nhường `PassThrough` khi bộ gõ Tiếng Việt mặc định của macOS đang bật (`TISCopyCurrentKeyboardInputSource`) hoặc đang ở Remote Desktop / ô mật khẩu / game auto-repeat.
- Phím tắt `Ctrl+Option+Z/B` phải bắt cả `KVK_ANSI_Z`/`KVK_ANSI_B` (tránh ký tự `Ω`/`∫`).

### 3. Windows & Linux

- **Windows**: Cài Admin vào `%ProgramFiles%\EnVi` (chống `CWE-426`), thư mục tạm GUID (chống `TOCTOU`), `ToUnicode` cờ `0x04` (giữ dead-key), cửa sổ Cài đặt Win32 gốc (System-DPI aware, lưu config nguyên tử `.tmp` → rename), parser JSON chịu được `,`, `:`, `}`, `\"` và fallback `config.json.bak` khi file 0 byte.
- **Linux**: `ibus-engine-ev` bọc `select.select(..., 0.05)` chống đơ bàn phím, xử lý `ENTER` qua daemon, Sway chỉ kiểm tra node `focused == True`, dọn daemon trong `do_destroy`.

### 4. UI & Website

- Ô chọn gọn ôm nội dung (`sizeToFit()` + `.required` horizontal hugging), `scroll-margin-top` cho mọi mục neo, ẩn scrollbar thô trên khối CLI, tôn trọng `prefers-reduced-motion`, văn phong tự nhiên 100% tiếng Việt/Anh.

### 5. Quy tắc báo cáo nhược điểm & vấn đề (Bắt buộc)

- Mọi khi liệt kê nhược điểm hoặc bất kỳ vấn đề nào đều PHẢI kèm **đề xuất xử lý cụ thể + phản biện & giải thích lý do** (vì sao chọn hướng đó, đánh đổi là gì, rủi ro nếu làm vội) — tuyệt đối không liệt kê suông.
