---
name: envi-release
description: Auto-run when bumping version, rebuilding EnVi.app / envi_wasm.wasm, or publishing a new cross-platform GitHub Release (macOS Universal, Windows 64+32-bit, Linux .deb/.tar.gz) for EnVi.
---

# EnVi Cross-Platform Release & Web Sync

## Khi nào kích hoạt

Khi người dùng yêu cầu phát hành bản mới, đồng bộ phiên bản đa nền tảng, hoặc cập nhật website `https://npst6.github.io/EnVi/`.

## Quy trình phát hành chuẩn `vX.Y.Z`

1. **Đồng bộ phiên bản `X.Y.Z` trên toàn bộ 13 manifest**:
   - `Cargo.toml`, `macos/EnViMenuBarApp/Info.plist`, `macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift`
   - `packaging/macos/ev.rb`, `packaging/windows/EnVi.iss`, `packaging/windows/AppxManifest.xml`
   - `packaging/linux/build_deb.sh`, `packaging/linux/ev.xml`, `packaging/linux/ibus-engine-ev`, `packaging/linux/io.github.npst6.EV.metainfo.xml`, `packaging/linux/snapcraft.yaml`
   - `packaging/android/build.gradle.kts`, `packaging/ios/EnViOnboardingViewController.swift`
2. **Biên dịch lại WebAssembly (nếu `core-ime` / `envi-wasm` thay đổi)**:
   - `cargo build --release --target wasm32-unknown-unknown -p envi-wasm && cp target/wasm32-unknown-unknown/release/envi_wasm.wasm docs/envi_wasm.wasm`
   - Đảm bảo `docs/index.html` dùng `fetch("envi_wasm.wasm?v=X.Y.Z")` (tự đồng bộ qua `scripts/update-readme.py`).
3. **Chạy Autopilot & Cổng kiểm chứng**:
   - `python3 scripts/autopilot.py --fix` → bắt buộc **14/14 shields PASS, 0 findings, 10/10 gates PASS**.
4. **Cài lại `/Applications/EnVi.app` chạy ngầm**:
   - `bash macos/EnViMenuBarApp/build_menubar_app.sh`
   - Tắt tiến trình cũ, copy vào `/Applications/EnVi.app`, mở bằng `open -g /Applications/EnVi.app` (tuyệt đối không bật Cài đặt đè màn hình), rồi `rm -rf target dist`.
5. **Đẩy `main` & gắn tag phát hành**:
   - `git add -A && git commit -m "Phát hành EnVi vX.Y.Z (...)" && git push origin main`
   - `git tag -a vX.Y.Z -m "EnVi vX.Y.Z" && git push origin vX.Y.Z`
   - Theo dõi ngắn bằng `gh run list --repo npst6/EnVi -w release.yml -L 1` (không để lệnh chờ treo nền).
