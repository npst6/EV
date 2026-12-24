# Đề xuất Tối ưu & Tự học hỏi — EV (`v0.9.13`)

*Cập nhật tự động ngày 2026-12-24 bởi `scripts/project-audit.py`.*

## 1. Chỉ số sức khỏe hiện tại
| Chỉ số | Giá trị đo được |
|---|---|
| Phiên bản mới nhất | `v0.9.13` |
| Số tệp nguồn Rust (`crates/`) | `37` tệp |
| Từ điển Tiếng Anh (`O(1)` Bloom Filter) | `176,634` từ (`215.6 KiB`) |
| Âm tiết Tiếng Việt (`O(1)` Bloom Filter) | `20,760` âm tiết (`35.5 KiB`) |
| Ngữ liệu văn/thơ/từ láy kiểm chứng | `219` câu kiểm chứng |
| Kích thước lõi WebAssembly (`docs/ev_wasm.wasm`) | `332.9 KiB` |
| Kích thước bộ cài macOS (`dist/EV-macos-arm64.dmg`) | `959.6 KiB` |

## 2. Top 3 đề xuất tối ưu ưu tiên tiếp theo
1. **Giữ quyền Accessibility cố định qua mọi bản build macOS (Chứng chỉ ký số ổn định):**
   - *Nguyên nhân:* Ký ad-hoc (`codesign --sign -`) đổi `CDHash` mỗi lần biên dịch.
   - *Giải pháp:* Dùng chứng chỉ ký cục bộ `EV Local Dev` (`./scripts/dev/setup-macos-local-cert.sh`) hoặc Apple Developer ID + Notarization khi phát hành rộng.
   - *Lợi ích:* 0 lần phải cấp lại quyền Accessibility khi nâng cấp EV.
2. **Tự phát hiện chuyển tab Chrome Remote Desktop tức thì qua `AXObserver`:**
   - *Nguyên nhân:* Hiện EV cập nhật tiêu đề tab Chrome khi chuyển cửa sổ; nếu chuyển tab trong cùng cửa sổ Chrome cần thao tác nhẹ.
   - *Giải pháp:* Đăng ký `kAXTitleChangedNotification` bằng `AXObserver` (event-driven, 0% CPU polling, 0 IPC trong `CGEventTap`).
   - *Lợi ích:* Tự động chuyển `PassThrough` ↔ Tiếng Việt 0ms khi chuyển tab Chrome Remote Desktop.
3. **Nâng cấp Windows lên TSF In-Process COM (`ITfTextInputProcessor`) & ký số EV Authenticode:**
   - *Nguyên nhân:* `WH_KEYBOARD_LL` hiện tại hoạt động tốt và vượt UIPI bằng Scheduled Task Admin, nhưng TSF in-process giúp hỗ trợ gạch chân tổ hợp chuẩn Windows 11 & miễn nhiễm UIPI mà không cần quyền Admin.
   - *Giải pháp:* Hoàn thiện lớp COM đăng ký `adapter_win.dll` với `regsvr32` và ký Authenticode khi có chứng chỉ thương mại.
   - *Lợi ích:* Trải nghiệm gõ native hoàn hảo trên mọi ứng dụng UWP/WinUI/Game Windows.
