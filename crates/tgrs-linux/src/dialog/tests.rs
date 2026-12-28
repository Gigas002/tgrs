use super::*;

#[test]
fn only_a_missing_dialog_is_unsupported() {
    let failed = ashpd::Error::Response(ResponseError::Other);
    assert_eq!(to_io_error(failed).kind(), io::ErrorKind::Other);
    let missing = ashpd::Error::NoResponse;
    assert_eq!(to_io_error(missing).kind(), io::ErrorKind::Unsupported);
}
