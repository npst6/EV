# Security Policy

## Privacy & Security Guarantees
- **100% Offline:** `EV` performs zero network requests and zero telemetry.
- **Secure Input Guard:** Automatically switches to `PassThrough` on password fields and macOS Secure Event Input (`IsSecureEventInputEnabled`).
- **Redacted Diagnostics:** `RedactedRingBuffer` masks keystrokes (`'*'`) by default.
- **Memory & FFI Safety:** Core crates enforce `#![forbid(unsafe_code)]`; OS FFI boundaries wrap every entry point in `std::panic::catch_unwind` with null-pointer guards.

## Reporting a Vulnerability
Please report security issues privately via email to **npst66@gmail.com** or through GitHub Security Advisories on `https://github.com/npst6/EV/security/advisories/new`.
Do not open public issues for unpatched vulnerabilities.
