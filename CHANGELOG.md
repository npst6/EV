# Lịch sử phiên bản VnKey (Changelog)

> Tài liệu này được sinh tự động bởi `scripts/update-changelog.py` từ Git tags & commits.

## [v1.0.28](https://github.com/npst6/VnKey/releases/tag/v1.0.28) — 2026-12-24

- fix: eliminate web-typing English fallback (strict URL remote check, no title reset, VN-first Smart Restore, streak repeat guard & default autocomplete fix) (v1.0.28) (`bc5cfad`)

## [v1.0.27](https://github.com/npst6/VnKey/releases/tag/v1.0.27) — 2026-12-24

- feat: redesign Win32 Settings 1:1 with macOS, always-on quiet auto-update, remove keylog code & shorten Update label (v1.0.27) (`1cdca56`)

## [v1.0.26](https://github.com/npst6/VnKey/releases/tag/v1.0.26) — 2026-12-24

- ui: simplify Windows tray right-click menu to match clean macOS layout (v1.0.26) (`97b2ad7`)

## [v1.0.25](https://github.com/npst6/VnKey/releases/tag/v1.0.25) — 2026-12-24

- feat: quiet menu-only updates (Win+Mac), crisp Segoe UI Win32 Settings, compact installer & Apple-style website spacing (v1.0.25) (`7144334`)

## [v1.0.24](https://github.com/npst6/VnKey/releases/tag/v1.0.24) — 2026-12-24

- perf: zero-alloc SendInput stack buffer, cached HKL, <5us remote bypass & broader remote app/web coverage (v1.0.24) (`419b84d`)

## [v1.0.23](https://github.com/npst6/VnKey/releases/tag/v1.0.23) — 2026-12-24

- fix: load UIAutomationTypes + Document URL probe on Windows PS 5.1 & normalize macOS Fullscreen remote hosts for true dual-V (v1.0.23) (`9cc1c39`)

## [v1.0.22](https://github.com/npst6/VnKey/releases/tag/v1.0.22) — 2026-12-24

- fix: true dual-V auto-yield (Win UIAutomation URL probe + Mac Fullscreen title strip), aligned Apple icon grid, release launch race (v1.0.22) (`1fdec69`)

## [v1.0.21](https://github.com/npst6/VnKey/releases/tag/v1.0.21) — 2026-12-24

- style(win): Apple HIG airy spacing (48px rows, above-card headers, inset hairline dividers) (v1.0.21) (`7b84d13`)

## [v1.0.20](https://github.com/npst6/VnKey/releases/tag/v1.0.20) — 2026-12-24

- perf: 3x faster batched macOS injection & zero per-key Win32 syscalls, auto dual-V remote yield, Win11 icon badges (v1.0.20) (`42f06be`)

## [v1.0.19](https://github.com/npst6/VnKey/releases/tag/v1.0.19) — 2026-12-24

- style(win): GDI+ anti-aliased Settings UI with compact macOS proportions & unified segmented controls (v1.0.19) (`e9b476c`)

## [v1.0.18](https://github.com/npst6/VnKey/releases/tag/v1.0.18) — 2026-12-24

- fix: macOS .cgAnnotatedSessionEventTap for Chrome Remote Desktop + Win32 Settings theme-matched pill selectors (v1.0.18) (`e5faca9`)

## [v1.0.17](https://github.com/npst6/VnKey/releases/tag/v1.0.17) — 2026-12-24

- fix: EV.iss upgrade lock, Shift release race, 49.7d tick wrap, 4MB clipboard, secure updater temp, tray method save, macOS Accessibility warning icon (v1.0.17) (`a333407`)
- docs(rules): bổ sung Luật 13 bắt buộc kèm đề xuất xử lý và phản biện khi nêu nhược điểm (`e1421ff`)
- fix(release): prefer brew gh for macOS DMG auto-attach (`ed8f06e`)

## [v1.0.16](https://github.com/npst6/VnKey/releases/tag/v1.0.16) — 2026-12-24

- feat(win): macOS-style pill toggle switches, segmented Telex/VNI/VIQR, solid accent Save & Close button (v1.0.16) (`24dfb68`)

## [v1.0.15](https://github.com/npst6/VnKey/releases/tag/v1.0.15) — 2026-12-24

- feat(win): modern Windows 11 Fluent tabbed card Settings UI with Dark Mode & ComCtl32 v6 manifest (v1.0.15) (`d1f306f`)
- chore(release): auto-attach locally signed macOS DMG immediately on release (`0c53835`)

## [v1.0.14](https://github.com/npst6/VnKey/releases/tag/v1.0.14) — 2026-12-24

- feat: 1-click visible update dialog (Win+Mac), browser autocomplete fix, full Win/Mac settings parity (v1.0.14) (`8e226f1`)

## [v1.0.13](https://github.com/npst6/VnKey/releases/tag/v1.0.13) — 2026-12-24

- feat: full cross-platform Clipboard Toolkit (VNI/TCVN3/strip/case), w-to-u option, and Settings Update button (v1.0.13) (`79e48c6`)

## [v1.0.12](https://github.com/npst6/VnKey/releases/tag/v1.0.12) — 2026-12-24

- feat: visible one-click updater (Win balloon + Mac notification), stable Mac signing, release not blocked by macOS (v1.0.12) (`26ef779`)

## [v1.0.11](https://github.com/npst6/VnKey/releases/tag/v1.0.11) — 2026-12-24

- fix: no macro loss, atomic config, DPI, Win settings parity, remote hosts, key log, release not blocked by macOS (v1.0.11) (`5455615`)

## [v1.0.10](https://github.com/npst6/VnKey/releases/tag/v1.0.10) — 2026-12-24

- fix(win): native Win32 Settings window + fix remote desktop Vietnamese typing (v1.0.10) (`54f430d`)
- Bật kiểm tra biên dịch chéo Windows ngay tại macOS, tự động gộp PR Dependabot, cơ chế rollback cập nhật và gỡ cài đặt sạch macOS (`7c9ef74`)
- Bổ sung tự động kiểm toán bảo mật offline (security-audit.yml), khóa ngân sách tốc độ/dung lượng (bench-guard.py) và tự gắn nhãn PR (`2756891`)
- Bổ sung Dependabot hàng tuần, tự sinh CHANGELOG.md và công cụ chẩn đoán 1 lệnh doctor.sh (`ab66681`)
- Tự động đồng bộ phiên bản & link tải trực tiếp từ GitHub Releases trên website VnKey (`601c376`)
- Bổ sung tự động hóa phát hành 1 lệnh (release.py), giám sát link tải hàng tuần (health-watch.yml) và pre-commit hook (`446d581`)
- Hiển thị rõ số phiên bản (v1.0.9) trực tiếp trên các nút tải của website và tự động đồng bộ qua autopilot (`e327555`)
- docs: tự động cập nhật README, phiên bản và thông tin dự án [skip ci] (`1907011`)
- Bảo vệ đường dẫn PSScriptRoot khi chạy kiểm thử WPF live trên CI Windows (`3ca2f8c`)

## [v1.0.9](https://github.com/npst6/VnKey/releases/tag/v1.0.9) — 2026-12-24

- Sửa lỗi cửa sổ WPF không mở được qua Remote Desktop (bỏ AllowsTransparency, thêm DWM Dark Titlebar & test WPF live trên CI Windows) v1.0.9 (`aaa670b`)
- Tự động đồng bộ phiên bản v1.0.8 & link tải VnKey trên toàn bộ 15 manifest, website và app local (`59b46fc`)
- Sửa lỗi biên dịch E0308 trên Windows ở win32_tray.rs (v1.0.8) (`f6aa22d`)
- Sửa Numpad VNI, Local Mutex, Macro xuống dòng, KeepAlive macOS, giới hạn stdin Linux, fuzz test và biểu mẫu cộng đồng (v1.0.7) (`aac5dbf`)
- Hỗ trợ phím tắt Ctrl+Shift & tự hồi icon TaskbarCreated trên Windows, sửa ev.desktop Linux, giảm chuyển động web và kiểm thử PowerShell CI (v1.0.6) (`1870802`)
- Hoàn thiện Dark/Light ComboBox + áp dụng nóng WPF, dọn AppxManifest và LaunchAgent (v1.0.5) (`38fdf63`)
- Sửa tên nhị phân VnKey.exe trong CI Windows (ci.yml) (`8cad9ec`)
- docs: tự động cập nhật README, phiên bản và thông tin dự án [skip ci] (`071e5a6`)
- Luôn bật tự động cập nhật ngầm định kỳ mỗi 6 giờ trên macOS & Windows (v1.0.4) (`ee69322`)
- Tinh gọn menu chuột phải Windows (5 mục có submenu) và nâng cấp cửa sổ WPF bo góc không viền (v1.0.3) (`8243683`)
- Bỏ thuật ngữ UIPI trên giao diện Windows, giữ nút bật tự khởi động quyền Admin gọn dễ hiểu (`e11a2d4`)
- Thiết kế lại toàn bộ UI Cài đặt Windows bằng WPF đồng bộ 1:1 với macOS (v1.0.2) (`871c668`)
