#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Synchronize EnVi offline English (12,000+) & Vietnamese (21,000+ syllables) dictionaries into Rust zero-dep tables."""

from __future__ import annotations

import pathlib
import unicodedata

ROOT = pathlib.Path(__file__).resolve().parent.parent
EN_SRC = ROOT / "data" / "corpus" / "english_exceptions.txt"
EN_RS = ROOT / "crates" / "core-ime" / "src" / "en_dict_generated.rs"
EN_BIN = ROOT / "crates" / "core-ime" / "src" / "en_dict.bin"
VN_SRC = ROOT / "data" / "corpus" / "vietnamese_dictionary.txt"
VN_WORDS = ROOT / "data" / "corpus" / "vietnamese_words.txt"
VN_PHRASES = ROOT / "data" / "corpus" / "vietnamese_phrases.txt"
VN_PAIRS_BIN = ROOT / "crates" / "core-ime" / "src" / "vn_pairs.bin"
EN_MANGLED = ROOT / "data" / "corpus" / "english_mangled.txt"
EN_GLUED = ROOT / "data" / "corpus" / "english_glued.txt"
VN_RS = ROOT / "crates" / "core-ime" / "src" / "vn_dict_generated.rs"
VN_BIN = ROOT / "crates" / "core-ime" / "src" / "vn_dict.bin"


def fnv1a_64(word: str, seed: int = 0xCBF29CE484222325) -> int:
    h = seed & 0xFFFFFFFFFFFFFFFF
    for b in word.encode("utf-8"):
        h ^= b
        h = (h * 0x0100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def write_bloom_filter(words: list[str], bin_path: pathlib.Path, bits_per_key: int = 12, k: int = 8) -> tuple[int, int]:
    """Pack words into a compact zero-relocation Kirsch-Mitzenmacher Bloom filter."""
    num_bits = max(1024, ((len(words) * bits_per_key + 63) // 64) * 64)
    buf = bytearray(num_bits // 8)
    for w in words:
        h1 = fnv1a_64(w, 0xCBF29CE484222325)
        h2 = fnv1a_64(w, 0x84222325CBF29CE4) | 1
        for i in range(k):
            bit = ((h1 + i * h2) & 0xFFFFFFFFFFFFFFFF) % num_bits
            buf[bit >> 3] |= 1 << (bit & 7)
    bin_path.write_bytes(buf)
    return len(words), len(buf)

# 12 Vietnamese vowel bases x 6 tones (ngang, sắc, huyền, hỏi, ngã, nặng)
VOWELS = {
    "a": "aáàảãạ",
    "ă": "ăắằẳẵặ",
    "â": "âấầẩẫậ",
    "e": "eéèẻẽẹ",
    "ê": "êếềểễệ",
    "i": "iíìỉĩị",
    "o": "oóòỏõọ",
    "ô": "ôốồổỗộ",
    "ơ": "ơớờởỡợ",
    "u": "uúùủũụ",
    "ư": "ưứừửữự",
    "y": "yýỳỷỹỵ",
}

# Standard Vietnamese onsets
ONSETS = [
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh",
    "l", "m", "n", "ng", "ngh", "nh", "p", "ph", "qu", "r", "s",
    "t", "th", "tr", "v", "x",
]

# (rime_string, tone_target_index, is_stop_coda)
# Covers all standard Vietnamese vowel nuclei + valid codas (`c, ch, m, n, ng, nh, p, t`)
RIMES: list[tuple[str, int, bool]] = [
    # Open single vowels
    ("a", 0, False), ("e", 0, False), ("ê", 0, False), ("i", 0, False),
    ("o", 0, False), ("ô", 0, False), ("ơ", 0, False), ("u", 0, False),
    ("ư", 0, False), ("y", 0, False),
    # Diphthongs & triphthongs (open)
    ("ai", 0, False), ("ao", 0, False), ("au", 0, False), ("ay", 0, False),
    ("âu", 0, False), ("ây", 0, False), ("eo", 0, False), ("êu", 0, False),
    ("ia", 0, False), ("iêu", 1, False), ("iu", 0, False),
    ("oa", 1, False), ("oai", 1, False), ("oao", 1, False), ("oau", 1, False), ("oay", 1, False),
    ("oe", 1, False), ("oê", 1, False), ("oeo", 1, False), ("oi", 0, False), ("ôi", 0, False),
    ("ơi", 0, False), ("ua", 0, False), ("uây", 1, False), ("uê", 1, False),
    ("uêu", 1, False), ("ui", 0, False), ("uôi", 1, False), ("uơ", 1, False),
    # Không có "uơi": "nguời", "tuơi" là "ươi" thiếu một móc.
    ("ưa", 0, False), ("ưi", 0, False),
    ("ươi", 1, False), ("ươu", 1, False), ("ưu", 0, False),
    ("uy", 1, False), ("uya", 1, False), ("uyu", 1, False), ("yu", 0, False), ("yêu", 1, False),
    # Closed single vowels (sonorant codas: m, n, ng, nh)
    ("am", 0, False), ("an", 0, False), ("ang", 0, False), ("anh", 0, False),
    ("ăm", 0, False), ("ăn", 0, False), ("ăng", 0, False),
    ("âm", 0, False), ("ân", 0, False), ("âng", 0, False),
    ("em", 0, False), ("en", 0, False), ("eng", 0, False),
    ("êm", 0, False), ("ên", 0, False), ("ênh", 0, False),
    ("im", 0, False), ("in", 0, False), ("inh", 0, False),
    ("om", 0, False), ("on", 0, False), ("ong", 0, False),
    ("ôm", 0, False), ("ôn", 0, False), ("ông", 0, False),
    ("ơm", 0, False), ("ơn", 0, False), ("ơng", 0, False),
    ("um", 0, False), ("un", 0, False), ("ung", 0, False),
    ("ưm", 0, False), ("ưng", 0, False), ("ưn", 0, False),
    ("ym", 0, False), ("yn", 0, False), ("ynh", 0, False),
    # Closed single vowels (stop codas: c, ch, p, t -> sắc & nặng only!)
    ("ac", 0, True), ("ach", 0, True), ("ap", 0, True), ("at", 0, True),
    ("ăc", 0, True), ("ăp", 0, True), ("ăt", 0, True),
    ("âc", 0, True), ("âp", 0, True), ("ât", 0, True),
    ("ec", 0, True), ("ep", 0, True), ("et", 0, True),
    ("êch", 0, True), ("êp", 0, True), ("êt", 0, True),
    ("ich", 0, True), ("ip", 0, True), ("it", 0, True),
    ("oc", 0, True), ("op", 0, True), ("ot", 0, True),
    ("ôc", 0, True), ("ôp", 0, True), ("ôt", 0, True),
    ("ơc", 0, True), ("ơp", 0, True), ("ơt", 0, True),
    ("uc", 0, True), ("up", 0, True), ("ut", 0, True),
    ("ưc", 0, True), ("ưp", 0, True), ("ưt", 0, True),
    ("ych", 0, True), ("yp", 0, True), ("yt", 0, True),
    # Closed diphthongs (sonorant codas)
    ("iêm", 1, False), ("iên", 1, False), ("iêng", 1, False),
    ("yêm", 1, False), ("yên", 1, False), ("yêng", 1, False),
    ("oam", 1, False), ("oan", 1, False), ("oang", 1, False), ("oanh", 1, False),
    ("oăm", 1, False), ("oăn", 1, False), ("oăng", 1, False),
    ("oem", 1, False), ("oen", 1, False), ("oeng", 1, False), ("oên", 1, False),
    ("oong", 1, False),
    ("uăm", 1, False), ("uăn", 1, False), ("uăng", 1, False),
    ("uân", 1, False), ("uâng", 1, False), ("uên", 1, False), ("uênh", 1, False),
    ("uôm", 1, False), ("uôn", 1, False), ("uông", 1, False),
    ("ươm", 1, False), ("ươn", 1, False), ("ương", 1, False),
    ("uyên", 2, False), ("uyênh", 2, False), ("uym", 1, False), ("uyn", 1, False), ("uynh", 1, False),
    # Closed diphthongs (stop codas -> sắc & nặng only!)
    ("iêc", 1, True), ("iêp", 1, True), ("iêt", 1, True),
    ("yêc", 1, True), ("yêp", 1, True), ("yêt", 1, True),
    ("oac", 1, True), ("oach", 1, True), ("oap", 1, True), ("oat", 1, True),
    ("oăc", 1, True), ("oăp", 1, True), ("oăt", 1, True),
    ("oec", 1, True), ("oep", 1, True), ("oet", 1, True), ("ooc", 1, True),
    ("uăc", 1, True), ("uăp", 1, True), ("uăt", 1, True),
    ("uât", 1, True), ("uêch", 1, True), ("uêt", 1, True),
    ("uôc", 1, True), ("uôp", 1, True), ("uôt", 1, True),
    ("ươc", 1, True), ("ươp", 1, True), ("ươt", 1, True),
    ("uych", 1, True), ("uyp", 1, True), ("uyt", 1, True), ("uyêt", 2, True), ("uyêch", 2, True),
]


def valid_onset_rime(onset: str, rime: str) -> bool:
    first = rime[0]
    front = first in ("e", "ê", "i", "y")
    if onset == "c" and front:
        return False
    if onset == "k" and not front:
        return False
    if onset == "g" and first in ("e", "ê", "i"):
        return False
    if onset == "gh" and first not in ("e", "ê", "i"):
        return False
    if onset == "ng" and first in ("e", "ê", "i"):
        return False
    if onset == "ngh" and first not in ("e", "ê", "i"):
        return False
    # `qu` combines with `a, ă, â, e, ê, i, y, ô (quốc/quốn/quột), ơ (quơ/quờ)`
    if onset == "qu" and first in ("o", "u", "ư"):
        return False
    if onset == "gi" and first == "y":
        return False
    if first == "y" and onset not in (
        "", "b", "ch", "d", "đ", "h", "k", "l", "m", "n", "nh", "ph", "qu", "s", "t", "th", "tr", "v", "x"
    ):
        return False
    return True


# Dấu tổ hợp NFD: sắc, huyền, hỏi, ngã, nặng.
TONE_MARKS = {chr(0x301): "1", chr(0x300): "2", chr(0x309): "3", chr(0x303): "4", chr(0x323): "5"}


def pair_key(syllable: str) -> str:
    """Chữ không dấu thanh + số thanh, để "hòa" và "hoà" là một. Phải khớp `syllable_key` trong rush.rs."""
    tone = "0"
    letters = []
    for ch in unicodedata.normalize("NFD", syllable.lower()):
        if ch in TONE_MARKS:
            tone = TONE_MARKS[ch]
        else:
            letters.append(ch)
    return unicodedata.normalize("NFC", "".join(letters)) + tone


def sync_vietnamese_pairs() -> tuple[int, int]:
    pairs: set[str] = set()
    for source in (VN_WORDS, VN_PHRASES):
        for line in source.read_text(encoding="utf-8").splitlines():
            if line.startswith("#"):
                continue
            words = line.replace("-", " ").split()
            for a, b in zip(words, words[1:]):
                if a.isalpha() and b.isalpha():
                    pairs.add(f"{pair_key(a)} {pair_key(b)}")
    return write_bloom_filter(sorted(pairs), VN_PAIRS_BIN, bits_per_key=14, k=10)


def sync_vietnamese_dictionary() -> int:
    syllables: set[str] = set()
    for onset in ONSETS:
        for rime, t_idx, is_stop in RIMES:
            if not valid_onset_rime(onset, rime):
                continue
            tones = (1, 5) if is_stop else (0, 1, 2, 3, 4, 5)
            base_v = rime[t_idx]
            if base_v not in VOWELS:
                continue
            # Chính tả tiếng Việt: `gi` + vần bắt đầu bằng `i` gộp hai chữ `i` (`gì`, `gìn`, `giếng`, `giết`),
            # nhưng không ghép `gi` + `ia`/`iu` (sẽ sinh sai 10 âm tiết đặt dấu lên `i` như `gía`, `gìa`, `gíu`).
            if onset == "gi" and rime in ("ia", "iu"):
                continue
            eff_onset = "g" if (onset == "gi" and rime.startswith("i")) else onset
            for t in tones:
                toned_v = VOWELS[base_v][t]
                word = eff_onset + rime[:t_idx] + toned_v + rime[t_idx + 1 :]
                syllables.add(unicodedata.normalize("NFC", word))
                # Also include classic tone variant for open `oa`, `oe`, `uy`, `uơ`
                if rime in ("oa", "oe", "uy", "uơ") and t != 0:
                    v0 = rime[0]
                    classic_w = eff_onset + VOWELS[v0][t] + rime[1:]
                    syllables.add(unicodedata.normalize("NFC", classic_w))

    # Also include every Vietnamese syllable from data/corpus/vietnamese_corpus.txt
    corpus = ROOT / "data" / "corpus" / "vietnamese_corpus.txt"
    if corpus.exists():
        for line in corpus.read_text(encoding="utf-8").splitlines():
            if "|" in line and not line.strip().startswith("#"):
                _, exp = line.split("|", 1)
                for w in exp.split():
                    wl = unicodedata.normalize("NFC", w.strip().lower())
                    if wl and not wl.isascii() and wl.isalpha():
                        syllables.add(wl)

    # Also include every Vietnamese syllable from data/corpus/vietnamese_words.txt
    if VN_WORDS.exists():
        for line in VN_WORDS.read_text(encoding="utf-8").splitlines():
            clean = line.strip()
            if not clean or clean.startswith("#"):
                continue
            for token in clean.replace("-", " ").replace("/", " ").split():
                wl = unicodedata.normalize("NFC", token.strip(".,;:!?()\"'").lower())
                if wl and not wl.isascii() and wl.isalpha():
                    syllables.add(wl)

    sorted_vn = sorted(syllables)
    VN_SRC.write_text(
        f"# Từ điển âm tiết Tiếng Việt chuẩn cho EnVi ({len(sorted_vn)} âm tiết NFC hợp lệ)\n"
        "# Sinh tự động từ quy tắc âm vị học tiếng Việt bởi scripts/sync-dictionaries.py.\n"
        + "\n".join(sorted_vn)
        + "\n",
        encoding="utf-8",
    )

    count, nbytes = write_bloom_filter(sorted_vn, VN_BIN, bits_per_key=14, k=10)
    pair_count, pair_bytes = sync_vietnamese_pairs()
    VN_RS.write_text(
        "// SPDX-License-Identifier: MIT OR Apache-2.0\n"
        "// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>\n"
        "// AUTO-GENERATED by scripts/sync-dictionaries.py — DO NOT EDIT MANUALLY.\n\n"
        "#![forbid(unsafe_code)]\n"
        "#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]\n\n"
        f"/// Ultra-compact zero-relocation Bloom filter ({count} NFC Vietnamese syllables in {nbytes} bytes, O(1) lookup).\n"
        'const VN_BLOOM_BITS: &[u8] = include_bytes!("vn_dict.bin");\n'
        "const VN_BLOOM_K: u64 = 10;\n"
        f"/// {pair_count} cặp âm tiết hay đi liền nhau, {pair_bytes} byte.\n"
        'const VN_PAIR_BITS: &[u8] = include_bytes!("vn_pairs.bin");\n\n'
        "#[inline]\n"
        "fn fnv1a_64(bytes: &[u8], seed: u64) -> u64 {\n"
        "    let mut h = seed;\n"
        "    for &b in bytes {\n"
        "        h ^= u64::from(b);\n"
        "        h = h.wrapping_mul(0x0100_0000_01b3);\n"
        "    }\n"
        "    h\n"
        "}\n\n"
        "/// Returns `true` if `word` (case-insensitive) is a valid Vietnamese syllable (`O(1)`).\n"
        "#[must_use]\n"
        "pub fn is_valid_vietnamese_syllable(word: &str) -> bool {\n"
        "    !word.is_empty() && contains(VN_BLOOM_BITS, &crate::tables::vn_to_lower(word))\n"
        "}\n\n"
        "/// Khóa là hai âm tiết dạng `syllable_key`, cách nhau một dấu cách.\n"
        "pub(crate) fn is_common_pair(key: &str) -> bool {\n"
        "    contains(VN_PAIR_BITS, key)\n"
        "}\n\n"
        "fn contains(bits: &[u8], key: &str) -> bool {\n"
        "    if bits.is_empty() {\n"
        "        return false;\n"
        "    }\n"
        "    let num_bits = (bits.len() as u64) * 8;\n"
        "    let h1 = fnv1a_64(key.as_bytes(), 0xcbf2_9ce4_8422_2325);\n"
        "    let h2 = fnv1a_64(key.as_bytes(), 0x8422_2325_cbf2_9ce4) | 1;\n"
        "    let mut i = 0u64;\n"
        "    while i < VN_BLOOM_K {\n"
        "        let bit = h1.wrapping_add(i.wrapping_mul(h2)) % num_bits;\n"
        "        let byte_idx = (bit >> 3) as usize;\n"
        "        let mask = 1u8 << (bit & 7);\n"
        "        if bits.get(byte_idx).copied().unwrap_or(0) & mask == 0 {\n"
        "            return false;\n"
        "        }\n"
        "        i += 1;\n"
        "    }\n"
        "    true\n"
        "}\n",
        encoding="utf-8",
    )
    return count


def _vowel_groups(s: str) -> int:
    groups = 0
    in_v = False
    for ch in s:
        if ch in "aeiouy":
            if not in_v:
                groups += 1
                in_v = True
        else:
            in_v = False
    return groups


def _is_bloom_reachable_english(w: str) -> bool:
    """Mathematically lossless pruning: words already guaranteed to be caught in 0 bytes by
    `smart_restore.rs` Rule 4 (non-VN onsets) or Rule 6 (>=2 vowel nuclei even after Telex
    consumes every `s/f/r/x/j/z/w`) never need bits in `en_dict.bin`."""
    if len(w) < 2:
        return False
    if w.startswith(
        ("bl", "br", "cl", "cr", "dr", "fl", "fr", "gl", "gr", "pl", "pr", "sc", "sh", "sk", "sl", "st")
    ):
        return False
    stripped = "".join(ch for ch in w if ch not in "sfrxjzw")
    if _vowel_groups(stripped) >= 2:
        return False
    return True


def sync_english_exceptions() -> int:
    words: set[str] = set()
    for raw in EN_SRC.read_text(encoding="utf-8").splitlines():
        line = raw.strip().lower()
        if not line or line.startswith("#"):
            continue
        if line.isascii() and line.isalpha():
            words.add(line)

    sorted_words = sorted(words)
    EN_SRC.write_text(
        "# Từ điển ngoại lệ Tiếng Anh & Thuật ngữ công nghệ cho Smart Restore của EnVi\n"
        "# Mỗi dòng 1 từ chữ thường; scripts/sync-dictionaries.py tự sắp xếp, lọc trùng và sinh mã Rust.\n"
        + "\n".join(sorted_words)
        + "\n",
        encoding="utf-8",
    )

    # Pack ONLY mathematically reachable words at 14 bits/key, k=10 (0.12% FPR, ~14 KB instead of 240 KB!)
    measured = {
        w
        for source in (EN_GLUED, EN_MANGLED)
        for w in source.read_text(encoding="utf-8").splitlines()
        if w and not w.startswith("#")
    }
    reachable_words = sorted({w for w in sorted_words if _is_bloom_reachable_english(w)} | measured)
    count, nbytes = write_bloom_filter(reachable_words, EN_BIN, bits_per_key=14, k=10)
    EN_RS.write_text(
        "// SPDX-License-Identifier: MIT OR Apache-2.0\n"
        "// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>\n"
        "// AUTO-GENERATED by scripts/sync-dictionaries.py — DO NOT EDIT MANUALLY.\n\n"
        "#![forbid(unsafe_code)]\n"
        "#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]\n\n"
        f"/// Ultra-compact zero-relocation Bloom filter ({count} reachable monosyllabic English/tech words from {len(sorted_words)} corpus in {nbytes} bytes, 0.12% FPR, O(1) lookup).\n"
        'const EN_BLOOM_BITS: &[u8] = include_bytes!("en_dict.bin");\n'
        "const BLOOM_K: u64 = 10;\n\n"
        "#[inline]\n"
        "fn fnv1a_64_ascii_lower(bytes: &[u8], seed: u64) -> u64 {\n"
        "    let mut h = seed;\n"
        "    for &b in bytes {\n"
        "        h ^= u64::from(b.to_ascii_lowercase());\n"
        "        h = h.wrapping_mul(0x0100_0000_01b3);\n"
        "    }\n"
        "    h\n"
        "}\n\n"
        "/// Returns `true` if `raw_ascii` (case-insensitive) is in the offline English/tech dictionary (`O(1)`).\n"
        "#[must_use]\n"
        "pub fn is_common_english_exception(raw_ascii: &str) -> bool {\n"
        "    if raw_ascii.len() < 2 || !raw_ascii.is_ascii() || EN_BLOOM_BITS.is_empty() {\n"
        "        return false;\n"
        "    }\n"
        "    let num_bits = (EN_BLOOM_BITS.len() as u64) * 8;\n"
        "    let h1 = fnv1a_64_ascii_lower(raw_ascii.as_bytes(), 0xcbf2_9ce4_8422_2325);\n"
        "    let h2 = fnv1a_64_ascii_lower(raw_ascii.as_bytes(), 0x8422_2325_cbf2_9ce4) | 1;\n"
        "    let mut i = 0u64;\n"
        "    while i < BLOOM_K {\n"
        "        let bit = h1.wrapping_add(i.wrapping_mul(h2)) % num_bits;\n"
        "        let byte_idx = (bit >> 3) as usize;\n"
        "        let mask = 1u8 << (bit & 7);\n"
        "        if EN_BLOOM_BITS.get(byte_idx).copied().unwrap_or(0) & mask == 0 {\n"
        "            return false;\n"
        "        }\n"
        "        i += 1;\n"
        "    }\n"
        "    true\n"
        "}\n",
        encoding="utf-8",
    )
    return count


def main() -> None:
    en_count = sync_english_exceptions()
    vn_count = sync_vietnamese_dictionary()
    print(f"Đã đồng bộ {en_count} từ Tiếng Anh & {vn_count} âm tiết Tiếng Việt vào lõi Rust.")


if __name__ == "__main__":
    main()
