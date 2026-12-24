#!/usr/bin/env bash
set -euo pipefail

# Narrow Mutation Testing for EV core invariants (anti-Coverage-Theater).
# Mutates critical guards across engine, smart_restore, and autocorrect one at a time
# and asserts `cargo test -p core-ime` FAILS (kills mutant).

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
BACKUP_DIR="$(mktemp -d)"
trap 'rm -rf "$BACKUP_DIR"' EXIT

test_mutant() {
    local rel_file="$1"
    local name="$2"
    local find_pat="$3"
    local repl_pat="$4"
    local target="$ROOT_DIR/$rel_file"
    local bak="$BACKUP_DIR/$(basename "$rel_file").bak"
    cp "$target" "$bak"
    python3 -c "
p = '$target'
s = open(p).read()
assert '''$find_pat''' in s, 'Pattern not found for mutant $name'
open(p, 'w').write(s.replace('''$find_pat''', '''$repl_pat''', 1))
"
    local rc=0
    if cargo test --quiet -p core-ime >/dev/null 2>&1; then
        rc=1
    fi
    cp "$bak" "$target"
    if [ "$rc" -ne 0 ]; then
        echo "SURVIVED (WEAK TEST): $name"
        exit 1
    else
        echo "KILLED: $name"
    fi
}

echo "==> Running 7-mutant suite across core-ime (engine + smart_restore + autocorrect)..."
test_mutant "crates/core-ime/src/engine.rs" "backspace_cap_guard" "if backspaces > self.config.max_backspaces_cap {" "if false && backspaces > self.config.max_backspaces_cap {"
test_mutant "crates/core-ime/src/engine.rs" "secure_input_passthrough" "if focus.is_secure_input" "if false && focus.is_secure_input"
test_mutant "crates/core-ime/src/engine.rs" "epoch_mismatch_guard" "else if event.epoch.focus_epoch != focus.focus_epoch {" "else if false && event.epoch.focus_epoch != focus.focus_epoch {"
test_mutant "crates/core-ime/src/engine.rs" "intervening_vowel_khoeo_guard" "if intervening_e_for_o {" "if false && intervening_e_for_o {"
test_mutant "crates/core-ime/src/smart_restore.rs" "smart_restore_multi_syllable_guard" "if vowel_groups >= 2 {" "if false && vowel_groups >= 2 {"
test_mutant "crates/core-ime/src/smart_restore.rs" "smart_restore_valid_vn_protection" "if is_valid_vietnamese_syllable(rendered) {" "if false && is_valid_vietnamese_syllable(rendered) {"
test_mutant "crates/core-ime/src/autocorrect.rs" "autocorrect_case_preserve_guard" "if is_vn_upper(template) {" "if false && is_vn_upper(template) {"

echo "PASS: 7/7 critical invariants killed (100% mutation kill rate)."
