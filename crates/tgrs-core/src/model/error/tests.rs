use super::ClientError;

#[test]
fn formats_with_and_without_code() {
    let rpc = ClientError::new(420, "FLOOD_WAIT_30");
    assert_eq!(rpc.to_string(), "FLOOD_WAIT_30 (code 420)");

    let local = ClientError::unavailable("no backend compiled in");
    assert_eq!(local.code, 0);
    assert_eq!(local.to_string(), "no backend compiled in");
}
