//! Kiểm chữ ký bản cập nhật. Vì sao: SHA256SUMS nằm cùng chỗ với bộ cài trên GitHub nên ai
//! chiếm được tài khoản GitHub thì thay được cả hai; khóa ký nằm ngoài GitHub (25/12/2026).

use ed25519_compact::{PublicKey, Signature};

/// Khóa công khai của khóa phát hành; khóa bí mật chỉ nằm trên máy phát hành.
pub const UPDATE_PUBLIC_KEY: [u8; 32] = [
    0xef, 0x96, 0x4e, 0x7c, 0x6c, 0x98, 0x19, 0x6f, 0x79, 0xa1, 0x88, 0x1e, 0xba, 0x29, 0x1b, 0x82,
    0x77, 0x9a, 0x37, 0x32, 0xb2, 0x77, 0xe3, 0xdd, 0x7c, 0x6b, 0xde, 0x6f, 0xf4, 0x75, 0xdb, 0x1c,
];

/// Chỉ trả `true` khi `SHA256SUMS` được ký cho đúng `tag` và mã băm của `asset` khớp `actual_sha`.
pub fn verify_update(
    public_key: &[u8; 32],
    tag: &str,
    sums: &[u8],
    signature: &[u8],
    asset: &str,
    actual_sha: &str,
) -> bool {
    // Ký cả số phiên bản: chặn đem bản cũ (đã ký hợp lệ) đăng lại dưới tên bản mới.
    let mut message = format!("EnVi {tag}\n").into_bytes();
    message.extend_from_slice(sums);
    let signed = PublicKey::from_slice(public_key)
        .and_then(|key| key.verify(&message, &Signature::from_slice(signature)?))
        .is_ok();
    signed && expected_sha(sums, asset).is_some_and(|e| e.eq_ignore_ascii_case(actual_sha))
}

fn expected_sha<'a>(sums: &'a [u8], asset: &str) -> Option<&'a str> {
    std::str::from_utf8(sums).ok()?.lines().find_map(|line| {
        let (sha, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim_start().trim_start_matches('*');
        (name == asset && sha.len() == 64).then_some(sha)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Khóa và chữ ký THỬ tạo bằng openssl, không phải khóa phát hành.
    const KEY: [u8; 32] = [
        0x19, 0x2d, 0x14, 0xda, 0xb5, 0xd5, 0x03, 0xa0, 0x54, 0x50, 0xd5, 0x4a, 0x9d, 0xfa, 0xfc,
        0x4b, 0x10, 0x7b, 0x15, 0x49, 0x05, 0x44, 0xf0, 0xc6, 0x02, 0xf5, 0x97, 0x90, 0x23, 0x50,
        0x8f, 0xef,
    ];
    const SIG: [u8; 64] = [
        0xd2, 0xf9, 0xeb, 0x6b, 0x6f, 0x78, 0x35, 0xf2, 0x70, 0x2d, 0xad, 0x0d, 0x32, 0x43, 0x76,
        0x9b, 0x2b, 0x47, 0xd3, 0x38, 0xa3, 0xa3, 0xe0, 0xd0, 0x5d, 0xaa, 0x09, 0xd5, 0x24, 0xaf,
        0xa2, 0xe3, 0x2c, 0xa4, 0x68, 0xb3, 0x3b, 0x6a, 0xe9, 0x27, 0x7f, 0xec, 0x13, 0xc5, 0x0e,
        0x30, 0xdb, 0x68, 0xf1, 0x0a, 0x92, 0x72, 0x01, 0x34, 0x8c, 0x2a, 0x06, 0x15, 0xe3, 0x61,
        0xb6, 0x8c, 0x1f, 0x05,
    ];

    fn sums() -> String {
        format!(
            "{}  EnVi-Setup.exe\n{}  EnVi-macos-arm64.dmg\n",
            "a".repeat(64),
            "b".repeat(64)
        )
    }

    fn check(tag: &str, sums: &str, sig: &[u8], sha: &str) -> bool {
        verify_update(&KEY, tag, sums.as_bytes(), sig, "EnVi-Setup.exe", sha)
    }

    #[test]
    fn accepts_openssl_signature() {
        assert!(check("v9.9.9", &sums(), &SIG, &"A".repeat(64)));
    }

    #[test]
    fn rejects_swapped_installer_with_rewritten_sums() {
        let forged = sums().replace(&"a".repeat(64), &"c".repeat(64));
        assert!(!check("v9.9.9", &forged, &SIG, &"c".repeat(64)));
    }

    #[test]
    fn rejects_old_release_replayed_under_new_tag() {
        assert!(!check("v10.0.0", &sums(), &SIG, &"a".repeat(64)));
    }

    #[test]
    fn rejects_missing_or_damaged_signature() {
        assert!(!check("v9.9.9", &sums(), &[], &"a".repeat(64)));
        assert!(!check("v9.9.9", &sums(), &[0; 64], &"a".repeat(64)));
    }

    #[test]
    fn rejects_wrong_file_hash() {
        assert!(!check("v9.9.9", &sums(), &SIG, &"d".repeat(64)));
    }
}
