# Security Policy

## Privacy & Security Guarantees

- **100% Offline Core:** `EnVi` has zero network dependencies in Rust (`Cargo.toml`) and sends zero telemetry or analytics.
- **Cryptographic Release Verification (`SHA-256` + `TLS 1.2+`):** Every official installer (`install-macos.sh`, `install-windows.ps1`, `install-linux.sh`) enforces HTTPS with TLS 1.2+ and verifies the downloaded archive against `SHA256SUMS.txt` before extracting or running anything.
- **Local Config Privacy (`0600`):** Local configuration (`config.json`) and exported diagnostics (`envi-diagnostics.json`) are written atomically with owner-only `0600` permissions on macOS and Linux.
- **Cross-Platform Secure Input / Password Guard:** Automatically switches to `PassThrough` on password/PIN fields across all 5 platforms (`IsSecureEventInputEnabled` on macOS, `ES_PASSWORD` on Windows, `IBus.InputPurpose.PASSWORD`/`PIN` on Linux, `isSecureTextEntry` on iOS with `RequestsOpenAccess = false`, and `TYPE_MASK_CLASS` + password variation on Android).
- **Redacted Diagnostics:** `RedactedRingBuffer` masks keystrokes (`'*'`) by default.
- **Memory & FFI Safety:** Core crates enforce `#![forbid(unsafe_code)]` and zero `unwrap`/`expect`/`panic!`; OS FFI boundaries wrap every entry point in `std::panic::catch_unwind` with null-pointer guards.
- **Website Hardening:** `https://npst6.github.io/EnVi/` enforces a strict `Content-Security-Policy` (`object-src 'none'`, local WASM only) and `referrer: no-referrer`.

## Reporting a Vulnerability

Please report security issues privately via email to **<npst66@gmail.com>** or through GitHub Security Advisories on `https://github.com/npst6/EnVi/security/advisories/new`.
Do not open public issues for unpatched vulnerabilities.
