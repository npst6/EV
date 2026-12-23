#!/usr/bin/env bash
set -euo pipefail

# Narrow Mutation Testing for EV core invariants (anti-Coverage-Theater, inspired by QLBH).
# Mutates critical guards one at a time and asserts `cargo test -p core-ime` FAILS (kills mutant).

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ENGINE="$ROOT_DIR/crates/core-ime/src/engine.rs"
BACKUP="$(mktemp)"
cp "$ENGINE" "$BACKUP"
trap 'cp "$BACKUP" "$ENGINE"; rm -f "$BACKUP"' EXIT

test_mutant() {
    local name="$1"
    local find_pat="$2"
    local repl_pat="$3"
    cp "$BACKUP" "$ENGINE"
    python3 -c "
p = '$ENGINE'
s = open(p).read()
assert '''$find_pat''' in s, 'Pattern not found for mutant $name'
open(p, 'w').write(s.replace('''$find_pat''', '''$repl_pat''', 1))
"
    if cargo test --quiet -p core-ime >/dev/null 2>&1; then
        echo "SURVIVED (WEAK TEST): $name"
        exit 1
    else
        echo "KILLED: $name"
    fi
}

echo "==> Running narrow mutation suite on core-ime..."
test_mutant "backspace_cap_guard" "if backspaces > self.config.max_backspaces_cap {" "if false && backspaces > self.config.max_backspaces_cap {"
test_mutant "secure_input_passthrough" "if focus.is_secure_input" "if false && focus.is_secure_input"
test_mutant "epoch_mismatch_guard" "else if event.epoch.focus_epoch != focus.focus_epoch {" "else if false && event.epoch.focus_epoch != focus.focus_epoch {"
test_mutant "intervening_vowel_khoeo_guard" "if intervening_other_vowel {" "if false && intervening_other_vowel {"

echo "PASS: 4/4 critical invariants killed (100% mutation kill rate)."
