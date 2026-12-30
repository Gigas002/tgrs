use super::*;

#[test]
fn read_bounded_accepts_exact_limit_and_rejects_oversized_payload() {
    let exact = vec![0xABu8; 64];
    assert_eq!(read_bounded(&exact[..], 64).unwrap(), exact);

    let too_big = [0xABu8; 65];
    let err = read_bounded(&too_big[..], 64).unwrap_err();
    assert!(err.contains("64 byte limit"), "unexpected error: {err}");
}
