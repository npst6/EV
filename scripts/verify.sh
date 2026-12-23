#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

echo "==> [1/5] cargo fmt --all -- --check"
cargo fmt --all -- --check

echo "==> [2/5] cargo test --workspace"
cargo test --workspace

echo "==> [3/5] cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> [4/5] Runtime invariant check (zero unwrap/expect/panic, zero network deps)"
if grep -rnE '\.(unwrap|expect)\(|panic!\(' crates/*/src/; then
    echo "FAIL: Found forbidden unwrap/expect/panic in crates/*/src/"
    exit 1
fi
if grep -rnE 'reqwest|hyper|tokio|ureq|curl|telemetry|sentry' Cargo.toml crates/*/Cargo.toml; then
    echo "FAIL: Found network/telemetry dependency"
    exit 1
fi

echo "==> [5/5] Validate Store XML manifests"
python3 -c "import xml.etree.ElementTree as ET; ET.parse('packaging/linux/io.github.npst6.EV.metainfo.xml'); ET.parse('packaging/windows/AppxManifest.xml'); print('XML_OK')"

echo "PASS: All EV local verification gates green."
