# Contributing to EnVi

Contributions are welcome!

## Requirements
- Run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` before opening a PR.
- No `unwrap()`, `expect()`, or `panic!()` in IME runtime, hooks, or FFI boundaries.
- Keep `unsafe` strictly isolated inside OS adapter modules with `// SAFETY:` invariants.
- No network/telemetry code; keep `EnVi` 100% offline.

## Licensing
Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in `EnVi` shall be dual-licensed under **MIT OR Apache-2.0**, without any additional terms or conditions.
