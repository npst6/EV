#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Synchronize EV offline English (12,000+) & Vietnamese (21,000+ syllables) dictionaries into Rust zero-dep tables."""

from __future__ import annotations

import pathlib
import unicodedata

ROOT = pathlib.Path(__file__).resolve().parent.parent
EN_SRC = ROOT / "data" / "corpus" / "english_exceptions.txt"
EN_RS = ROOT / "crates" / "core-ime" / "src" / "en_dict_generated.rs"
EN_BIN = ROOT / "crates" / "core-ime" / "src" / "en_dict.bin"
VN_SRC = ROOT / "data" / "corpus" / "vietnamese_dictionary.txt"
VN_WORDS = ROOT / "data" / "corpus" / "vietnamese_words.txt"
VN_RS = ROOT / "crates" / "core-ime" / "src" / "vn_dict_generated.rs"
VN_BIN = ROOT / "crates" / "core-ime" / "src" / "vn_dict.bin"


def fnv1a_48(word: str) -> int:
    """64-bit FNV-1a folded cleanly into 48 bits (6 bytes/entry, zero dyld relocations)."""
    h = 0xCBF29CE484222325
    for b in word.encode("utf-8"):
        h ^= b
        h = (h * 0x0100000001B3) & 0xFFFFFFFFFFFFFFFF
    return (h ^ (h >> 48)) & 0xFFFFFFFFFFFF


def write_packed_hash_table(words: list[str], bin_path: pathlib.Path) -> int:
    hashes = sorted({fnv1a_48(w) for w in words})
    if len(hashes) != len(words):
        raise RuntimeError(f"Hash collision detected in {bin_path.name}: {len(hashes)} != {len(words)}")
    blob = bytearray(len(hashes) * 6)
    for i, h in enumerate(hashes):
        blob[i * 6 : i * 6 + 6] = h.to_bytes(6, "big")
    bin_path.write_bytes(blob)
    return len(hashes)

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
    ("oa", 1, False), ("oai", 1, False), ("oao", 1, False), ("oay", 1, False),
    ("oe", 1, False), ("oeo", 1, False), ("oi", 0, False), ("ôi", 0, False),
    ("ơi", 0, False), ("ua", 0, False), ("uây", 1, False), ("uê", 1, False),
    ("uêu", 1, False), ("ui", 0, False), ("uôi", 1, False), ("uơ", 1, False),
    ("uơi", 1, False), ("ưa", 0, False), ("ưi", 0, False),
    ("ươi", 1, False), ("ươu", 1, False), ("ưu", 0, False),
    ("uy", 1, False), ("uya", 1, False), ("uyu", 1, False), ("yêu", 1, False),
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
    ("ưng", 0, False), ("ưn", 0, False), ("yn", 0, False),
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
    ("ưc", 0, True), ("ưt", 0, True),
    # Closed diphthongs (sonorant codas)
    ("iêm", 1, False), ("iên", 1, False), ("iêng", 1, False),
    ("yêm", 1, False), ("yên", 1, False), ("yêng", 1, False),
    ("oam", 1, False), ("oan", 1, False), ("oang", 1, False), ("oanh", 1, False),
    ("oăm", 1, False), ("oăn", 1, False), ("oăng", 1, False),
    ("oem", 1, False), ("oen", 1, False), ("oeng", 1, False), ("oên", 1, False),
    ("oong", 1, False),
    ("uân", 1, False), ("uâng", 1, False), ("uên", 1, False), ("uênh", 1, False),
    ("uôm", 1, False), ("uôn", 1, False), ("uông", 1, False),
    ("ươm", 1, False), ("ươn", 1, False), ("ương", 1, False),
    ("uyên", 2, False), ("uym", 1, False), ("uyn", 1, False), ("uynh", 1, False),
    # Closed diphthongs (stop codas -> sắc & nặng only!)
    ("iêc", 1, True), ("iêp", 1, True), ("iêt", 1, True), ("yêt", 1, True),
    ("oac", 1, True), ("oach", 1, True), ("oap", 1, True), ("oat", 1, True),
    ("oăc", 1, True), ("oăp", 1, True), ("oăt", 1, True),
    ("oec", 1, True), ("oep", 1, True), ("oet", 1, True), ("ooc", 1, True),
    ("uât", 1, True), ("uêch", 1, True), ("uêt", 1, True),
    ("uôc", 1, True), ("uôp", 1, True), ("uôt", 1, True),
    ("ươc", 1, True), ("ươp", 1, True), ("ươt", 1, True),
    ("uych", 1, True), ("uyp", 1, True), ("uyt", 1, True), ("uyêt", 2, True),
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
    if first == "y" and onset not in ("", "h", "k", "l", "m", "qu", "s", "t", "th", "tr", "v"):
        return False
    return True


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
            # Vietnamese orthography: `gi` + rime starting with `i` merges the two `i`s (`gì`, `gìn`, `giếng`, `giết`)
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
        f"# Từ điển âm tiết Tiếng Việt chuẩn cho EV ({len(sorted_vn)} âm tiết NFC hợp lệ)\n"
        "# Sinh tự động từ quy tắc âm vị học tiếng Việt bởi scripts/sync-dictionaries.py.\n"
        + "\n".join(sorted_vn)
        + "\n",
        encoding="utf-8",
    )

    count = write_packed_hash_table(sorted_vn, VN_BIN)
    VN_RS.write_text(
        "// SPDX-License-Identifier: MIT OR Apache-2.0\n"
        "// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>\n"
        "// AUTO-GENERATED by scripts/sync-dictionaries.py — DO NOT EDIT MANUALLY.\n\n"
        "#![forbid(unsafe_code)]\n"
        "#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]\n\n"
        f"/// Zero-relocation sorted 48-bit FNV-1a hash table ({count} NFC Vietnamese syllables, {count * 6} bytes).\n"
        'const VN_HASH_TABLE: &[u8] = include_bytes!("vn_dict.bin");\n\n'
        "#[inline]\n"
        "fn fnv1a_48(bytes: &[u8]) -> u64 {\n"
        "    let mut h: u64 = 0xcbf2_9ce4_8422_2325;\n"
        "    for &b in bytes {\n"
        "        h ^= u64::from(b);\n"
        "        h = h.wrapping_mul(0x0100_0000_01b3);\n"
        "    }\n"
        "    (h ^ (h >> 48)) & 0x0000_FFFF_FFFF_FFFF\n"
        "}\n\n"
        "#[inline]\n"
        "fn lookup_48(table: &[u8], target: u64) -> bool {\n"
        "    let mut lo = 0usize;\n"
        "    let mut hi = table.len() / 6;\n"
        "    while lo < hi {\n"
        "        let mid = lo + (hi - lo) / 2;\n"
        "        let base = mid * 6;\n"
        "        let Some(s) = table.get(base..base + 6) else {\n"
        "            return false;\n"
        "        };\n"
        "        let val = (u64::from(s[0]) << 40)\n"
        "            | (u64::from(s[1]) << 32)\n"
        "            | (u64::from(s[2]) << 24)\n"
        "            | (u64::from(s[3]) << 16)\n"
        "            | (u64::from(s[4]) << 8)\n"
        "            | u64::from(s[5]);\n"
        "        match val.cmp(&target) {\n"
        "            core::cmp::Ordering::Equal => return true,\n"
        "            core::cmp::Ordering::Less => lo = mid + 1,\n"
        "            core::cmp::Ordering::Greater => hi = mid,\n"
        "        }\n"
        "    }\n"
        "    false\n"
        "}\n\n"
        "/// Returns `true` if `word` (case-insensitive) is a valid Vietnamese syllable.\n"
        "#[must_use]\n"
        "pub fn is_valid_vietnamese_syllable(word: &str) -> bool {\n"
        "    if word.is_empty() {\n"
        "        return false;\n"
        "    }\n"
        "    let lower = word.to_lowercase();\n"
        "    lookup_48(VN_HASH_TABLE, fnv1a_48(lower.as_bytes()))\n"
        "}\n",
        encoding="utf-8",
    )
    return count


def fnv1a_64(word: str, seed: int = 0xCBF29CE484222325) -> int:
    h = seed & 0xFFFFFFFFFFFFFFFF
    for b in word.encode("utf-8"):
        h ^= b
        h = (h * 0x0100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def write_bloom_filter(words: list[str], bin_path: pathlib.Path, bits_per_key: int = 12, k: int = 8) -> tuple[int, int]:
    """Pack all English words into a compact zero-relocation Kirsch-Mitzenmacher Bloom filter."""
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
        "# Từ điển ngoại lệ Tiếng Anh & Thuật ngữ công nghệ cho Smart Restore của EV\n"
        "# Mỗi dòng 1 từ chữ thường; scripts/sync-dictionaries.py tự sắp xếp, lọc trùng và sinh mã Rust.\n"
        + "\n".join(sorted_words)
        + "\n",
        encoding="utf-8",
    )

    count, nbytes = write_bloom_filter(sorted_words, EN_BIN, bits_per_key=12, k=8)
    EN_RS.write_text(
        "// SPDX-License-Identifier: MIT OR Apache-2.0\n"
        "// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>\n"
        "// AUTO-GENERATED by scripts/sync-dictionaries.py — DO NOT EDIT MANUALLY.\n\n"
        "#![forbid(unsafe_code)]\n"
        "#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]\n\n"
        f"/// Ultra-compact zero-relocation Bloom filter ({count} English/tech words in {nbytes} bytes, O(1) lookup).\n"
        'const EN_BLOOM_BITS: &[u8] = include_bytes!("en_dict.bin");\n'
        "const BLOOM_K: u64 = 8;\n\n"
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
