use super::*;

#[test]
fn round_trip_encrypted_auth_key_with_aad() {
    let secret = "super-secret-keychain-passphrase";
    let aad = b"dc:2";
    let auth_key = vec![0xA5u8; 256];

    let sealed = seal(secret, aad, &auth_key).unwrap();
    assert!(is_encrypted_blob(&sealed));
    assert_ne!(
        &sealed[sealed.len() - auth_key.len()..],
        auth_key.as_slice()
    );

    let opened = open(secret, aad, &sealed).unwrap();
    assert_eq!(opened.as_slice(), auth_key.as_slice());
}

#[test]
fn nonces_are_unique_across_calls() {
    let secret = "same-key";
    let aad = b"dc:1";
    let a = seal(secret, aad, b"identical-auth-key").unwrap();
    let b = seal(secret, aad, b"identical-auth-key").unwrap();
    assert_ne!(a, b);
    assert_eq!(
        open(secret, aad, &a).unwrap().as_slice(),
        b"identical-auth-key"
    );
    assert_eq!(
        open(secret, aad, &b).unwrap().as_slice(),
        b"identical-auth-key"
    );
}

#[test]
fn wrong_key_or_wrong_aad_or_tampering_fails() {
    let secret = "right-key";
    let aad = b"dc:4";
    let mut sealed = seal(secret, aad, b"256-byte-key-material").unwrap();

    assert_eq!(
        open("wrong-key", aad, &sealed),
        Err(CryptoError::AeadFailed)
    );
    assert_eq!(open(secret, b"dc:5", &sealed), Err(CryptoError::AeadFailed));
    assert_eq!(open("", aad, &sealed), Err(CryptoError::MissingKey));

    let last = sealed.len() - 1;
    sealed[last] ^= 0x01;
    assert_eq!(open(secret, aad, &sealed), Err(CryptoError::AeadFailed));
}

#[test]
fn empty_key_uses_explicit_plaintext_tag_and_rotates_to_encrypted() {
    let aad = b"dc:2";
    let raw = seal("", aad, b"dev-auth-key").unwrap();
    assert!(!is_encrypted_blob(&raw));
    assert_eq!(open("", aad, &raw).unwrap().as_slice(), b"dev-auth-key");

    let upgraded = rotate("", "new-keychain-key", aad, &raw).unwrap();
    assert!(is_encrypted_blob(&upgraded));
    assert_eq!(
        open("new-keychain-key", aad, &upgraded).unwrap().as_slice(),
        b"dev-auth-key"
    );
    assert_eq!(open("", aad, &upgraded), Err(CryptoError::MissingKey));
}

#[test]
fn rejects_corrupt_or_truncated_blobs() {
    assert_eq!(open("k", b"aad", b"short"), Err(CryptoError::InvalidFormat));
    assert_eq!(
        open("k", b"aad", b"BADMAGIC1234567890"),
        Err(CryptoError::InvalidFormat)
    );
    assert_eq!(
        open("k", b"aad", b"TGRSKEY1short"),
        Err(CryptoError::InvalidFormat)
    );
}
