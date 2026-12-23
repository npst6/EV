# Đề xuất Tối ưu & Tự học hỏi — EV (`v0.9.5`)

*Cập nhật tự động ngày 2026-12-23 bởi `scripts/project-audit.py`.*

## 1. Chỉ số sức khỏe hiện tại
| Chỉ số | Giá trị đo được |
|---|---|
| Phiên bản mới nhất | `v0.9.5` |
| Số tệp nguồn Rust (`crates/`) | `33` tệp |
| Từ điển ngoại lệ Tiếng Anh (`O(log N)`) | `12112` từ |
| Ngữ liệu văn/thơ/từ láy Tiếng Việt | `142` câu kiểm chứng |
| Kích thước lõi WebAssembly (`docs/ev_wasm.wasm`) | `275.1 KiB` |
| Kích thước bộ cài macOS (`dist/EV-macos-arm64.dmg`) | `2904.2 KiB` |

## 2. Top 3 đề xuất tối ưu ưu tiên tiếp theo
1. **Giữ quyền Accessibility cố định qua mọi bản build macOS (Loại bỏ phiền toái bật lại quyền):**
   - *Nguyên nhân:* Ký ad-hoc (`codesign --sign -`) đổi `CDHash` mỗi lần biên dịch.
   - *Giải pháp:* Tạo chứng chỉ ký cục bộ `EV Local Dev` 1 lần bằng `./scripts/setup-macos-local-cert.sh` (hoặc Apple Developer ID khi phát hành rộng).
   - *Lợi ích:* 0 lần phải bật lại Accessibility khi nâng cấp EV.
2. **Tự phát hiện chuyển tab Chrome Remote Desktop theo thời gian thực (0ms lag):**
   - *Nguyên nhân:* Hiện EV mới cập nhật tiêu đề tab Chrome khi chuyển ứng dụng; nếu chuyển tab ngay bên trong 1 cửa sổ Chrome thì cần click nhẹ.
   - *Giải pháp:* Dùng `AXObserver` đăng ký sự kiện `kAXTitleChangedNotification` trên cửa sổ trình duyệt (hoàn toàn event-driven, 0 polling, 0 IPC trong `CGEventTap`).
   - *Lợi ích:* Chuyển qua lại giữa tab làm việc thường và tab Chrome Remote Desktop tự động 100%.
3. **Nén kích thước `ev_wasm.wasm` xuống < 45 KiB & mở rộng từ điển 1.000+ từ Anh/Việt:**
   - *Nguyên nhân:* Bản WASM hiện tại chưa qua `wasm-opt -Oz` + `lto = true` / `opt-level = "z"`.
   - *Giải pháp:* Thêm profile `[profile.release-wasm]` (`opt-level = "z"`, `lto = true`, `panic = "abort"`) và mở rộng `data/corpus/` lên 1.000+ từ phổ biến.
   - *Lợi ích:* Tải website `https://npst6.github.io/EV/` gần như tức thì, giảm RAM tiêu thụ trên di động.
