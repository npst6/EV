// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
//! Mã hóa xác thực (SHA-256-CTR + HMAC-SHA256, Encrypt-then-MAC) cho dữ liệu riêng trên Linux.
//!
//! Dùng chung định dạng `"v1:" + base64(nonce[16] || tag[32] || ciphertext)` với `ev_settings_data.py`
//! để bảo vệ danh sách gõ tắt (`macros`) và ứng dụng loại trừ (`bypassApps`) trên đĩa mà không cần
//! thư viện ngoài và không bao giờ bật hộp thoại keyring của môi trường desktop.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{json_escape, parse_json_string_array, parse_json_string_map};

/// Tiền tố phiên bản định dạng chuỗi mã hóa trên Linux.
pub const LINUX_SEALED_PREFIX: &str = "v1:";

/// Độ dài khóa gốc (256-bit) lưu tại `~/.local/share/ev/secret.key`.
pub const LINUX_SECRET_KEY_LEN: usize = 32;

/// Độ dài nonce ngẫu nhiên (128-bit) cho mỗi lần mã hóa.
const NONCE_LEN: usize = 16;

/// Độ dài thẻ xác thực HMAC-SHA256 (256-bit).
const TAG_LEN: usize = 32;

/// Giới hạn kích thước bản mã chấp nhận giải mã (khớp giới hạn 1 MB của tệp cấu hình).
const MAX_SEALED_RAW_LEN: usize = 1_048_576;

/// Các nhãn tách miền khóa con và thẻ xác thực (khớp từng byte với `ev_settings_data.py`).
const DOMAIN_ENC: &[u8] = b"envi-enc-v1";
const DOMAIN_MAC: &[u8] = b"envi-mac-v1";
const DOMAIN_TAG: &[u8] = b"envi-sealed-v1";

/// Hằng số khởi tạo H0..H7 của SHA-256 (FIPS 180-4).
const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// 64 hằng số vòng của SHA-256 (FIPS 180-4).
const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Bảng ký tự Base64 chuẩn RFC 4648.
const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Tính hàm băm SHA-256 thuần Rust (không phụ thuộc ngoài, không `unsafe`, không `panic`).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = SHA256_INIT;
    let bit_len = (data.len() as u64).wrapping_mul(8);

    // Xử lý các khối đầy đủ 64 byte trực tiếp từ lát dữ liệu đầu vào.
    let mut chunks = data.chunks_exact(64);
    for chunk in &mut chunks {
        sha256_compress(&mut h, chunk);
    }

    // Đệm khối cuối theo chuẩn FIPS 180-4: thêm byte 0x80, các byte 0x00, rồi độ dài 64-bit big-endian.
    let rem = chunks.remainder();
    let mut tail = [0u8; 128];
    tail[..rem.len()].copy_from_slice(rem);
    tail[rem.len()] = 0x80;
    let total_tail = if rem.len() < 56 { 64 } else { 128 };
    tail[total_tail - 8..total_tail].copy_from_slice(&bit_len.to_be_bytes());

    sha256_compress(&mut h, &tail[..64]);
    if total_tail == 128 {
        sha256_compress(&mut h, &tail[64..128]);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Nén một khối 64 byte vào trạng thái SHA-256 `h`.
fn sha256_compress(h: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for (i, slot) in w.iter_mut().enumerate().take(16) {
        let base = i * 4;
        let b0 = block.get(base).copied().unwrap_or(0);
        let b1 = block.get(base + 1).copied().unwrap_or(0);
        let b2 = block.get(base + 2).copied().unwrap_or(0);
        let b3 = block.get(base + 3).copied().unwrap_or(0);
        *slot = u32::from_be_bytes([b0, b1, b2, b3]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA256_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(hh);
}

/// Tính mã xác thực HMAC-SHA256 theo RFC 2104.
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Vec::with_capacity(64 + msg.len());
    for byte in k_block {
        inner.push(byte ^ 0x36);
    }
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);

    let mut outer = [0u8; 96];
    for (i, byte) in k_block.iter().enumerate() {
        outer[i] = byte ^ 0x5c;
    }
    outer[64..96].copy_from_slice(&inner_hash);
    sha256(&outer)
}

/// So sánh hai mảng 32 byte theo thời gian hằng để tránh rò rỉ thông tin qua độ trễ.
fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Mã hóa lát byte sang Base64 chuẩn RFC 4648 (có đệm `=`).
fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = input.get(i + 1).copied().unwrap_or(0);
        let b2 = input.get(i + 2).copied().unwrap_or(0);
        let triple = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);

        out.push(B64_TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(B64_TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if i + 1 < input.len() {
            out.push(B64_TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(B64_TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

/// Quy đổi một ký tự ASCII Base64 về giá trị 0..63; trả `None` nếu ký tự không hợp lệ.
fn b64_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Giải mã chuỗi Base64 chuẩn RFC 4648; từ chối chuỗi sai độ dài hoặc chứa ký tự lạ.
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks_exact(4) {
        let c0 = b64_val(chunk[0])?;
        let c1 = b64_val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if pad2 && !pad3 {
            return None;
        }
        let c2 = if pad2 { 0 } else { b64_val(chunk[2])? };
        let c3 = if pad3 { 0 } else { b64_val(chunk[3])? };
        let triple =
            (u32::from(c0) << 18) | (u32::from(c1) << 12) | (u32::from(c2) << 6) | u32::from(c3);
        out.push(((triple >> 16) & 0xff) as u8);
        if !pad2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !pad3 {
            out.push((triple & 0xff) as u8);
        }
    }
    Some(out)
}

/// Áp dụng dòng khóa SHA-256-CTR (phép XOR đối xứng cho cả mã hóa và giải mã).
fn xor_keystream(k_enc: &[u8; 32], nonce: &[u8; NONCE_LEN], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut block_input = [0u8; 32 + NONCE_LEN + 4];
    block_input[..32].copy_from_slice(k_enc);
    block_input[32..32 + NONCE_LEN].copy_from_slice(nonce);

    for (counter, chunk) in data.chunks(32).enumerate() {
        let ctr_bytes = (counter as u32).to_be_bytes();
        block_input[32 + NONCE_LEN..].copy_from_slice(&ctr_bytes);
        let keystream = sha256(&block_input);
        for (byte, ks) in chunk.iter().zip(keystream.iter()) {
            out.push(byte ^ ks);
        }
    }
    out
}

/// Tính thẻ xác thực Encrypt-then-MAC cho `(nonce, ciphertext)`.
fn compute_sealed_tag(k_mac: &[u8; 32], nonce: &[u8; NONCE_LEN], ciphertext: &[u8]) -> [u8; 32] {
    let mut mac_input = Vec::with_capacity(DOMAIN_TAG.len() + NONCE_LEN + ciphertext.len());
    mac_input.extend_from_slice(DOMAIN_TAG);
    mac_input.extend_from_slice(nonce);
    mac_input.extend_from_slice(ciphertext);
    hmac_sha256(k_mac, &mac_input)
}

/// Đường dẫn chuẩn của khóa mã hóa Linux ứng với thư mục `home`: `~/.local/share/ev/secret.key`.
pub fn linux_secret_key_path(home: &Path) -> PathBuf {
    home.join(".local")
        .join("share")
        .join("ev")
        .join("secret.key")
}

/// Đọc khóa gốc 32 byte trên Linux; từ chối symlink/FIFO, thiếu tệp hoặc sai kích thước.
pub fn load_linux_secret_key(home: &Path) -> Option<[u8; LINUX_SECRET_KEY_LEN]> {
    let path = linux_secret_key_path(home);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() != LINUX_SECRET_KEY_LEN as u64 {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let arr: [u8; LINUX_SECRET_KEY_LEN] = bytes.try_into().ok()?;
    Some(arr)
}

/// Mã hóa danh sách `macros` và `bypass_apps` thành chuỗi `"v1:<base64>"`.
pub fn seal_linux_private(
    key: &[u8; LINUX_SECRET_KEY_LEN],
    nonce: &[u8; NONCE_LEN],
    macros: &BTreeMap<String, String>,
    bypass_apps: &[String],
) -> String {
    let macro_entries: Vec<String> = macros
        .iter()
        .map(|(k, v)| format!("{}:{}", json_escape(k), json_escape(v)))
        .collect();
    let app_entries: Vec<String> = bypass_apps.iter().map(|a| json_escape(a)).collect();
    let mut plaintext = format!(
        "{{\"macros\":{{{}}},\"bypassApps\":[{}]}}",
        macro_entries.join(","),
        app_entries.join(",")
    )
    .into_bytes();

    let mut k_enc = hmac_sha256(key, DOMAIN_ENC);
    let mut k_mac = hmac_sha256(key, DOMAIN_MAC);
    let ciphertext = xor_keystream(&k_enc, nonce, &plaintext);
    plaintext.fill(0);
    let tag = compute_sealed_tag(&k_mac, nonce, &ciphertext);
    k_enc.fill(0);
    k_mac.fill(0);

    let mut raw = Vec::with_capacity(NONCE_LEN + TAG_LEN + ciphertext.len());
    raw.extend_from_slice(nonce);
    raw.extend_from_slice(&tag);
    raw.extend_from_slice(&ciphertext);
    format!("{LINUX_SEALED_PREFIX}{}", base64_encode(&raw))
}

/// Giải mã chuỗi `"v1:<base64>"` lấy lại `(macros, bypass_apps)`.
///
/// Luôn kiểm tra chữ ký HMAC theo thời gian hằng trước khi giải mã; trả `None` nếu sai khóa,
/// sai tiền tố, bị sửa đổi hoặc không phải UTF-8/JSON hợp lệ.
pub fn unseal_linux_private(
    key: &[u8; LINUX_SECRET_KEY_LEN],
    sealed: &str,
) -> Option<(BTreeMap<String, String>, Vec<String>)> {
    let payload = sealed.strip_prefix(LINUX_SEALED_PREFIX)?;
    if payload.len() > MAX_SEALED_RAW_LEN * 2 {
        return None;
    }
    let raw = base64_decode(payload)?;
    if raw.len() < NONCE_LEN + TAG_LEN || raw.len() > MAX_SEALED_RAW_LEN {
        return None;
    }

    let nonce: [u8; NONCE_LEN] = raw.get(..NONCE_LEN)?.try_into().ok()?;
    let given_tag: [u8; TAG_LEN] = raw.get(NONCE_LEN..NONCE_LEN + TAG_LEN)?.try_into().ok()?;
    let ciphertext = raw.get(NONCE_LEN + TAG_LEN..)?;

    let mut k_mac = hmac_sha256(key, DOMAIN_MAC);
    let expected_tag = compute_sealed_tag(&k_mac, &nonce, ciphertext);
    k_mac.fill(0);
    if !ct_eq_32(&given_tag, &expected_tag) {
        return None;
    }

    let mut k_enc = hmac_sha256(key, DOMAIN_ENC);
    let mut plain_bytes = xor_keystream(&k_enc, &nonce, ciphertext);
    k_enc.fill(0);
    let parsed = std::str::from_utf8(&plain_bytes).ok().and_then(|s| {
        let trimmed = s.trim();
        if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
            return None;
        }
        let macros = parse_json_string_map(trimmed, "macros");
        let bypass_apps = parse_json_string_array(trimmed, "bypassApps");
        Some((macros, bypass_apps))
    });
    plain_bytes.fill(0);
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_lower(bytes: &[u8]) -> String {
        let mut s = String::with_capacity(bytes.len() * 2);
        for b in bytes {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            hex_lower(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex_lower(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // Kiểm tra trường hợp đệm 2 khối (độ dài 56 byte).
        assert_eq!(
            hex_lower(&sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_case_2() {
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex_lower(&mac),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn seal_and_unseal_round_trip_and_rejects_tamper() {
        let key = [0x42u8; 32];
        let nonce = [0x11u8; 16];
        let mut macros = BTreeMap::new();
        macros.insert("vn".to_owned(), "Việt Nam".to_owned());
        macros.insert("addr".to_owned(), "123 \"Phố Huế\"\nHà Nội".to_owned());
        let apps = vec!["code".to_owned(), "Alacritty".to_owned()];

        let sealed = seal_linux_private(&key, &nonce, &macros, &apps);
        assert!(sealed.starts_with(LINUX_SEALED_PREFIX));
        assert!(!sealed.contains("Việt Nam"));
        assert!(!sealed.contains("Alacritty"));

        let decoded = unseal_linux_private(&key, &sealed);
        assert_eq!(decoded, Some((macros, apps)));

        // Sai khóa phải bị từ chối.
        let wrong_key = [0x43u8; 32];
        assert_eq!(unseal_linux_private(&wrong_key, &sealed), None);

        // Sửa 1 byte trong bản mã phải bị từ chối bởi HMAC.
        let mut raw =
            base64_decode(sealed.trim_start_matches(LINUX_SEALED_PREFIX)).unwrap_or_default();
        if let Some(last) = raw.last_mut() {
            *last ^= 0x01;
        }
        let tampered = format!("{LINUX_SEALED_PREFIX}{}", base64_encode(&raw));
        assert_eq!(unseal_linux_private(&key, &tampered), None);

        // Chuỗi không có tiền tố v1: phải bị từ chối.
        assert_eq!(unseal_linux_private(&key, "abc"), None);
    }

    #[test]
    fn load_linux_secret_key_reads_exact_32_bytes() {
        let dir = std::env::temp_dir().join(format!("envi-lsec-{}", std::process::id()));
        let key_path = linux_secret_key_path(&dir);
        if let Some(parent) = key_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let key = [0x7au8; 32];
        assert!(std::fs::write(&key_path, key).is_ok());
        assert_eq!(load_linux_secret_key(&dir), Some(key));

        // Tệp sai kích thước phải trả None.
        assert!(std::fs::write(&key_path, [0x7au8; 16]).is_ok());
        assert_eq!(load_linux_secret_key(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn matches_python_interop_vector() {
        // Chuỗi do `ev_settings_data.seal_private(b"\x42"*32, {"vn": "Việt Nam"}, ["code"], nonce=b"\x11"*16)` sinh ra.
        const PY_VECTOR: &str = "v1:ERERERERERERERERERERERTDr6u9g+50jnr1kxshQp/EmnurIRM8O3SJHSmuksC1Ix26Yj1NeQd5J5ILvTdFIAUlqnLe7rPRHW4k5uEwuCHy7A3H+C2eaQTzlbuO6Z7LbZ/kXQ==";
        let key = [0x42u8; 32];
        let nonce = [0x11u8; 16];
        let mut macros = BTreeMap::new();
        macros.insert("vn".to_owned(), "Việt Nam".to_owned());
        let apps = vec!["code".to_owned()];

        assert_eq!(seal_linux_private(&key, &nonce, &macros, &apps), PY_VECTOR);
        assert_eq!(unseal_linux_private(&key, PY_VECTOR), Some((macros, apps)));
    }
}
