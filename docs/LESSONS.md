# EV Engineering Lessons Log (Never Repeat)

| Date | Bug / Pitfall Caught | Root Cause | Fix & Guard |
|---|---|---|---|
| 2026-12-24 | `nguyeenx` produced `"nguỹên"` instead of `"nguyễn"` | `select_tone_target` Rule 1 only checked `vowels.len() == 2` for diacritic vowels, missing 3-vowel cluster `uyê`. | Generalized Rule 1 to `vowels.len() >= 2` (check `ươ` first, else last diacritic vowel). Guarded by `golden_telex_core_qu_gi_and_tones`. |
| 2026-12-24 | VNI `vie6t5` false-restored to `"vie6t5"` | `should_smart_restore` checked digits in `raw_ascii` instead of `rendered`, treating VNI tone digits as code identifiers. | Check `rendered` for mixed digit + alpha so consumed VNI digits pass cleanly while `http2`/`v2test` still restore. |
| 2026-12-24 | `https://a.vn` broke at `:`/`/` before Smart Restore | `handle_char` treated `:` and `/` as word boundaries. | Preserved URL/code connectors (`:`, `/`, `_`, `@`, `-`) in word buffer for Smart Restore. |
| 2026-12-24 | `ww` -> `w` undo triggered Smart Restore back to `"ww"` | `'w'` is in `NON_VIETNAMESE_LETTERS` so Smart Restore overwrote the intentional `ww -> w` undo. | Added `skip_smart_restore` + `reverted_raw = true` on intentional Telex double-key undos (`ww`, `aaa`, `eee`, `ooo`, `ddd`). |
| 2026-12-24 | Clippy `not_unsafe_ptr_arg_deref` on `extern "C"` FFI | Public `extern "C"` functions dereferenced raw pointers without `unsafe` qualifier. | Marked raw-pointer FFI functions `pub unsafe extern "C" fn` with `# Safety` contracts (zero C ABI change). |
| 2026-12-24 | macOS `EV.app` dropped every accented Unicode char (`xin ch t c cc b`) | `CGEvent(virtualKey: 0xFE, ...)` is out-of-range on macOS (`0x00..0x7F`), so WindowServer/Chromium silently discarded every injected Unicode key. | Always use `virtualKey: 0` with `keyboardSetUnicodeString(stringLength: 1, ...)` (1 UTF-16 char per `CGEvent`). |
