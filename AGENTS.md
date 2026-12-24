# AGENTS.md — EV Entry Point (≤ 12 lines)
1. Read first: `docs/guides/AUTOPILOT.md` (7-loop self-evolving autopilot) · `docs/guides/DEVELOPMENT_RULES.md` (12 binding dev rules) · `docs/guides/INVARIANTS.md` (hard limits) · `docs/guides/PROJECT_MAP.md` (crate map) · `docs/guides/LESSONS.md` (past bugs — NEVER repeat; append a row + regression test/Gate 10 guard for every new bug fixed).
2. Strict Rust: `#![forbid(unsafe_code)]` in `ime-protocol`, `core-ime`, `diag-harness`, `adapter-linux`, `adapter-mobile`. Zero `unwrap()`, `expect()`, `panic!()` in all `crates/*/src/**`.
3. Isolated FFI: `unsafe` is ONLY allowed inside `adapter-mac` (`secure_input.rs`, `ffi.rs`) and `adapter-win` (`ffi.rs`), MUST have `// SAFETY:` invariants, null-pointer guards, and `std::panic::catch_unwind`.
4. Privacy & Offline: 0 external network/telemetry crates. `RedactedRingBuffer` masks keystrokes (`'*'`) by default. Secure input / password fields MUST always `PassThrough`.
5. Red-Before-Fix: Every bug fix MUST add a failing regression test first (golden, replay, or FFI) before editing production code.
6. Verify before commit/push: run `./scripts/verify.sh` (fmt + test + clippy `-D warnings` + invariant grep + Store XML check). Never claim "done" without real command output.
7. Anti-Hallucination: Never invent OS APIs; explicitly tag untested host GUI/OS integrations as `UNVERIFIED_ON_HOST`.
8. Reporting & Continuous Learning: Concise Vietnamese (≤ 10 lines), features at bottom; ALL commits in clear Vietnamese; append every new bug to `docs/guides/LESSONS.md`; end every milestone with concrete, measured optimization proposals in `docs/guides/OPTIMIZATION_PROPOSALS.md`.
9. Zero Friction & Clean Hygiene: Zero third-party UI/app/project brand names anywhere (sole author `Nguyen Phuc Son Tung`); auto-update MUST be 100% silent (no blocking `NSAlert`, never steal focus); NEVER call `usleep` inside `CGEventTap`; NEVER leave hung background tasks running.
