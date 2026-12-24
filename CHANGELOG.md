# Lịch sử phiên bản VnKey (Changelog)

> Tài liệu này được sinh tự động bởi `scripts/update-changelog.py` từ Git tags & commits.

## [v1.0.9](https://github.com/npst6/VnKey/releases/tag/v1.0.9) — 2026-12-24

- Sửa lỗi cửa sổ WPF không mở được qua Remote Desktop (bỏ AllowsTransparency, thêm DWM Dark Titlebar & test WPF live trên CI Windows) v1.0.9 (`aaa670b`)
- Tự động đồng bộ phiên bản v1.0.8 & link tải VnKey trên toàn bộ 15 manifest, website và app local (`59b46fc`)

## [v1.0.8](https://github.com/npst6/VnKey/releases/tag/v1.0.8) — 2026-12-24

- Sửa lỗi biên dịch E0308 trên Windows ở win32_tray.rs (v1.0.8) (`f6aa22d`)

## [v1.0.7](https://github.com/npst6/VnKey/releases/tag/v1.0.7) — 2026-12-24

- Sửa Numpad VNI, Local Mutex, Macro xuống dòng, KeepAlive macOS, giới hạn stdin Linux, fuzz test và biểu mẫu cộng đồng (v1.0.7) (`aac5dbf`)

## [v1.0.6](https://github.com/npst6/VnKey/releases/tag/v1.0.6) — 2026-12-24

- Hỗ trợ phím tắt Ctrl+Shift & tự hồi icon TaskbarCreated trên Windows, sửa ev.desktop Linux, giảm chuyển động web và kiểm thử PowerShell CI (v1.0.6) (`1870802`)

## [v1.0.5](https://github.com/npst6/VnKey/releases/tag/v1.0.5) — 2026-12-24

- Hoàn thiện Dark/Light ComboBox + áp dụng nóng WPF, dọn AppxManifest và LaunchAgent (v1.0.5) (`38fdf63`)
- Sửa tên nhị phân VnKey.exe trong CI Windows (ci.yml) (`8cad9ec`)
- docs: tự động cập nhật README, phiên bản và thông tin dự án [skip ci] (`071e5a6`)

## [v1.0.4](https://github.com/npst6/VnKey/releases/tag/v1.0.4) — 2026-12-24

- Luôn bật tự động cập nhật ngầm định kỳ mỗi 6 giờ trên macOS & Windows (v1.0.4) (`ee69322`)

## [v1.0.3](https://github.com/npst6/VnKey/releases/tag/v1.0.3) — 2026-12-24

- Tinh gọn menu chuột phải Windows (5 mục có submenu) và nâng cấp cửa sổ WPF bo góc không viền (v1.0.3) (`8243683`)
- Bỏ thuật ngữ UIPI trên giao diện Windows, giữ nút bật tự khởi động quyền Admin gọn dễ hiểu (`e11a2d4`)
- Thiết kế lại toàn bộ UI Cài đặt Windows bằng WPF đồng bộ 1:1 với macOS (v1.0.2) (`871c668`)
- docs: tự động cập nhật README, phiên bản và thông tin dự án [skip ci] (`01b398a`)

## [v1.0.2](https://github.com/npst6/VnKey/releases/tag/v1.0.2) — 2026-12-24

- Thiết kế lại toàn bộ UI Cài đặt Windows bằng WPF đồng bộ 1:1 với macOS (v1.0.2) (`cbd7dc4`)
- Thêm thẻ xác minh Google Search Console cho VnKey (`844afbb`)
- Tối ưu SEO Google (FAQPage JSON-LD, hreflang) và tự động gửi IndexNow khi deploy (`e4e8dcc`)

## [v1.0.1](https://github.com/npst6/VnKey/releases/tag/v1.0.1) — 2026-12-24

- Sửa triệt để lỗi gõ tiếng Việt 2 chiều qua điều khiển từ xa (v1.0.1) (`da31990`)

## [v1.0.0](https://github.com/npst6/VnKey/releases/tag/v1.0.0) — 2026-12-24

- Đổi tên thương hiệu sang VnKey v1.0.0, đồng bộ đa nền tảng và tối ưu SEO Google (`360fdf1`)

## [v0.9.24](https://github.com/npst6/VnKey/releases/tag/v0.9.24) — 2026-12-24

- Bộ cài Windows 1 chạm (0 nút Next, tự chạy quyền Admin & khởi động cùng hệ thống) v0.9.24 (`5977cb2`)

## [v0.9.23](https://github.com/npst6/VnKey/releases/tag/v0.9.23) — 2026-12-24

- Gom lõi đa nền tảng ev-runtime và xử lý toàn bộ nhược điểm v0.9.23 (`85d0689`)

## [v0.9.22](https://github.com/npst6/VnKey/releases/tag/v0.9.22) — 2026-12-24

- Thêm tùy chọn gõ trực tiếp vào máy từ xa (macOS, Windows, Linux) ở v0.9.22 (`6f15210`)

## [v0.9.21](https://github.com/npst6/VnKey/releases/tag/v0.9.21) — 2026-12-24

- Sửa lỗi biên dịch Windows v0.9.21 và tối ưu gõ tiếng Việt qua điều khiển từ xa đa nền tảng (`e793f69`)

## [v0.9.20](https://github.com/npst6/VnKey/releases/tag/v0.9.20) — 2026-12-24

- Phát hành EV v0.9.20: giải mã VK_PACKET (0xE7) & fallback ANSI trên Windows để gõ tiếng Việt 100% trên máy Windows bị điều khiển từ xa (`2f26e65`)

## [v0.9.19](https://github.com/npst6/VnKey/releases/tag/v0.9.19) — 2026-12-24

- Phát hành EV v0.9.19: sửa toàn bộ lỗi bảng Cài đặt Windows (-STA/Hidden, mở lại icon bật Cài đặt, tìm đúng Program Files, lưu JSON sạch, update ngầm) (`61401fa`)

## [v0.9.18](https://github.com/npst6/VnKey/releases/tag/v0.9.18) — 2026-12-24

- Phát hành EV v0.9.18: thêm icon khay hệ thống V đỏ / E xanh trên Windows và ghi nhớ tab Remote Desktop chống xung đột Win->Mac (`029e4aa`)

## [v0.9.17](https://github.com/npst6/VnKey/releases/tag/v0.9.17) — 2026-12-24

- Phát hành EV v0.9.17: sửa triệt để gõ từ Windows sang Mac (fallback keyCode khi unicodeString rỗng) và sửa lỗi mất chữ đúp ee/dd/aa/oo/uu trên Windows (`83ec436`)
- Loại bỏ hoàn toàn bảng Unicode 16.0 của Rust std bằng bộ xử lý tiếng Việt 0-table, giảm mạnh dung lượng binary & WASM (`e15f0d6`)
- Cắt giảm 94% en_dict.bin (240->15 KB, độ chính xác gấp 4x), giảm ~35% dung lượng EV.app & 61% WASM (`3d88f81`)
- Tối ưu độ nặng & tài nguyên EV (E-core không ép P-core, cache icon menu bar, trả trang RAM khởi động, gọn từ điển/WASM) (`485470b`)
- Sửa lỗi tràn 64 ký tự giữa URL dài, chống App Nap macOS, thêm postrm .deb, zap Homebrew & tối ưu WASM O(1) (`9697b68`)
- chore(ci): bump softprops/action-gh-release from 2 to 3 (#1) (`61b920b`)
- Tạo 3 skill chuyên biệt cho dự án EV (ev-autopilot, ev-release, ev-ime-qa) (`4bd8568`)
- Bật Swatinem/rust-cache cho GitHub Pages và Nightly Mutation CI (`dd4e1a8`)
- Tối ưu tốc độ test local (verify.sh --fast + 5 lá chắn mới) & bật rust-cache cho Release CI (`47de9b7`)
- Sửa toàn bộ lỗi nhỏ nhất (Ctrl+Opt+Z/B macOS, Gế->Ghế + luật c/k, TIS detector, IBus 50ms select, Win High-DPI, iOS 123/V-E, WASM cache-bust) (`d1f95c2`)
- Chia nhỏ CI thành 6 job chạy song song + bật Swatinem/rust-cache giúp tăng tốc 3x-5x (`71eac41`)

## [v0.9.16](https://github.com/npst6/VnKey/releases/tag/v0.9.16) — 2026-12-24

- Phát hành EV v0.9.16 (ưu tự do, 21.627 âm tiết, 1 MB, update ngầm 0 popup, vá CWE-426) (`11e48d2`)
- Vá lỗ hổng CWE-426/TOCTOU Windows, nâng cấp charset NFD/HOA/VNI, JSON parser chuẩn, cache Secure Input 0 IPC, Bloom 0.31% FPR & bàn phím 123 Android (`f92f186`)
- Đồng bộ văn phong tự nhiên cho cửa sổ Cài đặt trên Windows và Linux (`26b9cad`)
- Ẩn thanh trượt ngang thô ở khối lệnh cài CLI trên website (`950c96f`)
- Tối ưu diện tích hiển thị & nối hiệu ứng scroll-reveal cho toàn bộ thẻ trên website (`376e9df`)
- Tối ưu mật độ & diện tích hiển thị trên cả website và app macOS (`5a24267`)
- Đổi câu phụ Hero trên website cho gọn, mượt và tự nhiên hơn (`1e91b7e`)
- Tinh chỉnh nốt câu chữ tiếng Việt & tiếng Anh trên website cho tự nhiên tuyệt đối (`daef383`)
- Chau chuốt câu chữ giới thiệu trên website & README cho tự nhiên, tinh tế hơn (`8bb8e2d`)
- Bỏ chữ EV dư cạnh biểu tượng trên thanh menu website (`d99af63`)
- Thêm hiệu ứng chuyển động mượt (GPU-only, tôn trọng prefers-reduced-motion) trên website EV (`ee24cc6`)
- Tối ưu bố cục chữ & căn dòng cân đối trên website EV (text-wrap: balance, đồng bộ 21.627 âm tiết) (`c7b00c7`)

## [v0.9.15](https://github.com/npst6/VnKey/releases/tag/v0.9.15) — 2026-12-24

- phát hành EV v0.9.15: logo vector E (xanh) V (đỏ) sắc nét tự động đồng bộ 4 nền tảng + website (sync-logo.swift), gộp Windows 64-bit & 32-bit thành 1 bộ cài duy nhất EV-Setup.exe (`20273dc`)
- phát hành EV v0.9.14: bổ sung bộ cài 1 chạm Windows (EV-Setup-x64.exe) & EV-linux-x86_64.deb, sửa triệt để lỗi xuống dòng & làm mới UI/UX website tải 1 chạm (`36673e4`)
- tối ưu SEO toàn diện cho website EV (canonical, OpenGraph, Twitter Card, JSON-LD SoftwareApplication, robots.txt, sitemap.xml và GitHub topics) (`b27e256`)
- đồng bộ đủ 4 tab tính năng (Cơ bản, Gõ tắt Macro, Ứng dụng bỏ qua, Hệ thống + sao lưu config.json.bak) cho giao diện cài đặt Windows & Linux ngang bằng macOS (`f224105`)
- thiết kế lại trang web intro chuẩn Apple Tahoe Liquid Glass, khóa bảo mật CSP 0 bên thứ 3 & 0 innerHTML, tự động nhận diện OS thành 1 nút tải trực tiếp duy nhất (`80dddbb`)
- bỏ mục Donate khỏi README và trình bày lại giao diện README gọn đẹp, hiện đại (`f23f628`)
- xây dựng chế độ tự động hóa toàn diện EV Autopilot (7 vòng lặp, 14 lá chắn tình huống xấu, tự chữa lành & đề xuất) và gom tài liệu vào docs/guides/ (`22394be`)
- dọn gọn thư mục gốc GitHub: gom tệp cộng đồng vào .github/ và tệp pháp lý vào docs/legal/ (`426bb45`)
- dọn sạch thư mục thừa macos/VietImeApp cũ (gộp PreferencesWindow & entitlements vào EVMenuBarApp) (`b956692`)
- sắp xếp gọn cấu trúc thư mục project: gom script phụ vào scripts/dev, xóa ev-ime.service thừa, cập nhật PROJECT_MAP, OPTIMIZATION_PROPOSALS và .gitignore (`7ea1f2a`)
- docs: tự động cập nhật README, phiên bản và thông tin dự án [skip ci] (`0bd4f45`)
- phát hành EV v0.9.13: chống đá nhau 2 bộ gõ trên cả 4 nền tảng, đồng bộ Macro/Bypass/Diagnostics Windows & Linux, AX timeout 50ms & macOS Universal Binary (`70cb024`)
