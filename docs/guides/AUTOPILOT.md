# EnVi Autopilot — Chế độ Tự động hóa Toàn diện (Self-Evolving IME Engine)

> **Mục tiêu:** Đóng gói toàn bộ tinh hoa kỹ thuật, bài học thực chiến, tư duy phản biện, tiêu chuẩn UI/UX, hiệu năng và bảo mật của dự án **EnVi** thành một **vòng lặp tự động 7 bước khép kín** chạy được cả cục bộ (`python3 scripts/autopilot.py --fix`) lẫn tự động trên GitHub Actions.

---

## 7 Vòng lặp Tự động hóa (Áp dụng bắt buộc cho mọi phiên AI & CI)

### Vòng 1 — Tư duy Phản biện & Giả định Tình huống Xấu (Adversarial Pre-Mortem)

Trước mọi thay đổi, tự phản biện qua **12 tình huống xấu thực tế** đã từng gặp hoặc có thể xảy ra:

1. **Chống đá nhau 2 bộ gõ (Remote Desktop):** Chrome Remote Desktop (`<canvas>`), RustDesk (`com.carriez.rustdesk`), AnyDesk, TeamViewer, RDP, noVNC, Guacamole, Parsec trên **cả 4 OS** (`macOS` · `Windows` · `Linux` · `Android`) phải tự nhường (`PassThrough`) trong **0ms** khi chuyển app/tab, nhớ `knownRemoteHosts` qua Fullscreen & reboot, và chặn lưu tiêu đề chung (`Google Chrome`, `New Tab`).
2. **App đích bị treo (Beachball / Frozen Window):** Mọi lời gọi IPC Accessibility (`AXUIElement`) phải có trần `AXUIElementSetMessagingTimeout(0.05s)` để không bao giờ kéo treo `CGEventTap`.
3. **Giữ phím dài trong game (`WASD`) & Press-and-Hold:** Tự động bỏ qua sự kiện auto-repeat (`keyboardEventAutorepeat` trên macOS, ngưỡng lặp `45ms` trên Windows) để không giật hoặc mất nhân vật.
4. **Gõ nhanh dính phím (Fast Rollover):** Pacing thích ứng phần cứng (`120µs` / `240µs` Apple Silicon, `650µs` Intel/Low-Power), sử dụng keyCode `0x2A` không va chạm `a-z`.
5. **Ô mật khẩu & bảo mật hệ thống:** Bắt buộc `PassThrough` trên macOS (`IsSecureEventInputEnabled`), Windows (`ES_PASSWORD` + `GetClassNameW`), Linux (`IBUS_INPUT_PURPOSE_PASSWORD`), Android (`TYPE_MASK_CLASS`), iOS (`isSecureTextEntry`).
6. **Va chạm Việt ↔ Anh & Code/CLI:** Bảo vệ tuyệt đối âm tiết tiếng Việt (`ưu`, `lưu`, `cứu`, `thưở`, `xoong`, `soóc`, `moóc`, `hừm`, `nguyễn`, `hoặc`, `được`, `lats`→`lát`, `rets`→`rét`) song song Smart Restore cho CLI/code (`--flag`, `$VAR`, `https://`, `aws`, `git`, `ssh`, `sql`).
7. **Bàn phím ngoài US QWERTY:** Phím tắt đổi chế độ phải hỗ trợ cả mã phím lẫn ký tự Unicode (`AZERTY`/`Dvorak`/`Colemak`).
8. **Hỏng tệp cấu hình do mất điện:** Ghi nguyên tử + duy trì bản sao lưu xoay vòng `config.json.bak` (`0600`) trên macOS, Windows và Linux.
9. **Chống kẹt bộ đệm (Panic Reset):** Luôn có phím thoát hiểm tức thì (`Ctrl+Option+Esc` macOS, `Ctrl+Alt+Esc` Windows).
10. **Lỗi mã hóa tiếng Việt Windows PowerShell 5.1:** Mọi tệp `.ps1` có tiếng Việt bắt buộc có **UTF-8 BOM** (`EF BB BF`) — tự động kiểm tra và tự vá.
11. **Kiến trúc phần cứng đa dạng:** macOS Universal Binary (`arm64 + x86_64`), Windows x64, Linux x86_64 `.deb` + `.tar.gz`.
12. **Quyền riêng tư Clipboard:** Đánh dấu `org.nspasteboard.TransientType` khi chuyển mã Clipboard (tuyệt đối không dùng `ConcealedType` vì làm lỗi web app trên Chromium).

### Vòng 2 — Tự động Phát hiện & Tự động Sửa lỗi (Red-Before-Fix + Self-Healing)

- **Tự chữa lành cơ học (`python3 scripts/autopilot.py --fix`):** tự format `cargo fmt`, tự vá UTF-8 BOM cho `.ps1`, tự dọn rác `__pycache__`/`.DS_Store`, tự đồng bộ `README.md` + `CITATION.cff` + `OPTIMIZATION_PROPOSALS.md`.
- **Sửa bug nghiệp vụ (Red-Before-Fix):** Luôn viết bài test tái hiện lỗi (đỏ trước) trong `all_lessons_regression_tests.rs` hoặc adapter test → vá tận gốc → ghi 1 dòng vào `docs/guides/LESSONS.md` → khóa chống tái diễn vào Gate 10 của `scripts/verify.sh`.

### Vòng 3 — Tiêu chuẩn UI/UX Đỉnh cao (Tối giản × Zero Friction)

- **Không gian kính thống nhất:** 1 nền `NSVisualEffectView(.hudWindow)` không đường kẻ dọc ngăn cách, thanh tab viên thuốc nổi phía trên, bảng cài đặt gọn không trống đáy.
- **Chi tiết chuẩn Apple:** Icon SF Symbol squircle `26×26` đồng nhất từng dòng, `masksToBounds = true`, bảng `NSTableView` trong suốt (`headerView = nil`, `style = .plain`, `drawsBackground = false`), tự theo Light/Dark của OS, song ngữ Việt/Anh.
- **0% ma sát người dùng:** Khởi động im lặng trên thanh menu (không tự bật cửa sổ Cài đặt), mở lại `<15ms`, mọi cơ chế bảo vệ (mật khẩu, Remote Desktop, auto-repeat) **chạy tự động ngầm** — không bày nút bật/tắt gây rối.

### Vòng 4 — Tiêu chuẩn Hiệu năng & Dung lượng Cực hạn

- Tổng từ điển nhị phân (`en_dict.bin + vn_dict.bin`) **≤ 300 KB** (`O(1)` Bloom Filter), WebAssembly **≤ 450 KB**.
- Độ trễ lõi **p99 < 50 µs/phím**, hot path `CGEventTap` **0 cấp phát bộ nhớ**, mobile RAM ceiling **≤ 256 KiB**.
- Tự thích ứng phần cứng qua `HardwareTuning` (Apple Silicon / Intel / Low-Power / Mobile).

### Vòng 5 — Tiêu chuẩn Bảo mật & Riêng tư Tuyệt đối

- **100% Offline:** 0 crate mạng/telemetry trong toàn bộ Rust workspace; `#![forbid(unsafe_code)]` ở lõi; 0 `unwrap`/`expect`/`panic!`.
- **Chuỗi cung ứng sạch:** Mọi bộ cài & auto-updater ép **TLS 1.2+** và xác thực **SHA-256** trước khi giải nén/ghi đè (không có nhánh tải fallback thiếu SHA-256).
- **Quyền tệp tối thiểu:** `0600` cho `config.json`, `config.json.bak`, `envi-diagnostics.json`; nhật ký chẩn đoán `RedactedRingBuffer` che toàn bộ ký tự đã gõ thành `'*'`.

### Vòng 6 — Đồng bộ Đa nền tảng & Kiểm chứng 3 OS

- Mọi tính năng mới (Macro, Bypass Apps, Anti-conflict, Diagnostics, Config Backup) ưu tiên đồng bộ đầy đủ giữa macOS, Windows, Linux và Android.
- Bắt buộc chạy `./scripts/verify.sh` (**10/10 cổng**) cục bộ và xác nhận CI 3 OS (`ubuntu-latest`, `macos-15`, `windows-latest`) XANH trước khi phát hành.

### Vòng 7 — Tự học hỏi & Tự đề xuất Hướng phát triển

- Chạy định kỳ mỗi tuần (`.github/workflows/weekly-audit.yml`) và sau mỗi mốc lớn qua `python3 scripts/autopilot.py --fix`:
  - Đo lại toàn bộ chỉ số sức khỏe thật (số bài test, số bài học trong `LESSONS.md`, dung lượng dict/WASM/repo, điểm phủ 14 lá chắn tình huống xấu).
  - Xuất bảng **Đề xuất nâng cấp ưu tiên** (Bảo mật · Hiệu năng · UI/UX · Đa nền tảng) vào `docs/guides/OPTIMIZATION_PROPOSALS.md`.
