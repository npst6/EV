---
name: envi-autopilot
description: Auto-run on every code edit, bug fix, or audit in EnVi (~/Projects/EnVi) to enforce Red-Before-Fix, 14 adversarial shields, 10 verify.sh gates, zero third-party branding, and clean teardown.
---

# EnVi Autopilot — Quy trình Tự động & Chống Tái diễn

## Khi nào kích hoạt

Tự động áp dụng cho mọi thay đổi mã nguồn, sửa lỗi, tối ưu hiệu năng/UI hoặc kiểm toán trong `~/Projects/EnVi` (dự án **EnVi**, độc lập hoàn toàn với các dự án khác, tác giả duy nhất: `Nguyen Phuc Son Tung`).

## Quy trình 5 bước bắt buộc

1. **Đọc ngữ cảnh gốc trước khi sửa**:
   - Kiểm tra [AGENTS.md](../../../AGENTS.md), [docs/guides/LESSONS.md](../../../docs/guides/LESSONS.md) và [docs/guides/AUTOPILOT.md](../../../docs/guides/AUTOPILOT.md).
   - Không bao giờ để sót tên giao diện/app/dự án bên thứ 3 nào trong code, comment, UI, website hay README.
2. **Red-Before-Fix**:
   - Mọi lỗi mới phải bổ sung ca kiểm thử hồi quy vào `crates/core-ime/tests/all_lessons_regression_tests.rs` (hoặc crate tương ứng) và ghi thêm 1 dòng vào `docs/guides/LESSONS.md`.
3. **Luật cứng Rust & Bảo mật**:
   - 0 `unwrap()`/`expect()`/`panic!()` trong `crates/*/src/**`.
   - 0 thư viện mạng/telemetry trong `Cargo.toml`.
   - Mọi tệp PowerShell (`.ps1`) bắt buộc giữ **UTF-8 BOM (`0xEF 0xBB 0xBF`)** cho PowerShell 5.1.
   - Mọi cập nhật tự động chạy **ngầm 100%, không bật `NSAlert`, không cướp focus**.
4. **Kiểm chứng tự động**:
   - Trong lúc code nhanh: `./scripts/verify.sh --fast` (~2s).
   - Trước khi commit/push: `python3 scripts/autopilot.py --fix` (**14/14 lá chắn PASS, 0 cảnh báo, 10/10 cổng xanh**) + `./scripts/mutate-core.sh` (4/4 killed) nếu sửa `core-ime`.
5. **Dọn sạch trước khi kết thúc**:
   - Xóa `target/` và `dist/` sau khi cài xong `/Applications/EnVi.app` (chạy bằng `open -g` để không bật cửa sổ Cài đặt).
   - Đảm bảo **0 background task treo/sót**, commit bằng tiếng Việt rõ ràng và đẩy lên `origin main`.
