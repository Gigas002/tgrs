use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use tokio::sync::oneshot;

use super::*;

type PortalResult = io::Result<Option<Vec<String>>>;

struct FakeRequest {
    response: Option<oneshot::Receiver<PortalResult>>,
    closed: Arc<AtomicUsize>,
}

impl FakeRequest {
    fn pending() -> (Self, oneshot::Sender<PortalResult>, Arc<AtomicUsize>) {
        let (tx, rx) = oneshot::channel();
        let closed = Arc::new(AtomicUsize::new(0));
        (
            Self {
                response: Some(rx),
                closed: Arc::clone(&closed),
            },
            tx,
            closed,
        )
    }
}

impl PortalRequest for FakeRequest {
    async fn next_response(&mut self) -> io::Result<Option<Vec<String>>> {
        match self.response.take() {
            Some(rx) => rx.await.unwrap_or_else(|_| {
                Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "fake portal response sender dropped",
                ))
            }),
            None => Ok(None),
        }
    }

    async fn close(&self) {
        self.closed.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn only_a_missing_dialog_is_unsupported() {
    let failed = decode_response(2, HashMap::new()).unwrap_err();
    assert_eq!(failed.kind(), io::ErrorKind::Other);
    let missing = bus_error(io::Error::other("no session bus"));
    assert_eq!(missing.kind(), io::ErrorKind::Unsupported);
}

#[test]
fn request_path_sanitizes_unique_name() {
    let path = request_path(":1.42", "ashpd_abc123").unwrap();
    assert_eq!(
        path.as_str(),
        "/org/freedesktop/portal/desktop/request/1_42/ashpd_abc123"
    );
}

#[test]
fn decode_response_handles_success_cancelled_and_other() {
    let mut results = HashMap::new();
    results.insert(
        "uris".to_owned(),
        OwnedVariant::try_from(Variant::from(vec![
            "file:///tmp/a.txt",
            "file:///tmp/b.png",
        ]))
        .unwrap(),
    );
    assert_eq!(
        decode_response(RESPONSE_SUCCESS, results).unwrap(),
        Some(vec![
            "file:///tmp/a.txt".to_owned(),
            "file:///tmp/b.png".to_owned()
        ])
    );
    assert_eq!(
        decode_response(RESPONSE_CANCELLED, HashMap::new()).unwrap(),
        None
    );
    assert_eq!(
        decode_response(2, HashMap::new()).unwrap_err().kind(),
        io::ErrorKind::Other
    );
}

#[tokio::test]
async fn closing_app_sends_portal_request_close_while_dialog_is_open() {
    let (request, _hold_open, closed) = FakeRequest::pending();
    // Stay open for the initial check and one poll tick while awaiting `Response`, then signal stop.
    let checks = AtomicUsize::new(0);

    let picked = pick_files_with(
        request,
        Duration::ZERO,
        || checks.fetch_add(1, Ordering::SeqCst) >= 2,
        |uri| Some(PathBuf::from(uri)),
    )
    .await
    .unwrap();

    assert_eq!(picked, None);
    assert!(
        checks.load(Ordering::SeqCst) >= 3,
        "must have polled stop() inside the wait loop"
    );
    assert_eq!(
        closed.load(Ordering::SeqCst),
        1,
        "portal Request.Close must be called when stop() fires while the dialog is open"
    );
}

#[tokio::test]
async fn selected_uris_are_mapped_without_calling_close() {
    let (request, reply, closed) = FakeRequest::pending();
    reply
        .send(Ok(Some(vec![
            "file:///tmp/photo.png".to_owned(),
            "https://example.com/ignored".to_owned(),
        ])))
        .unwrap();

    let picked = pick_files_with(
        request,
        Duration::from_millis(50),
        || false,
        |uri| uri.strip_prefix("file://").map(PathBuf::from),
    )
    .await
    .unwrap();

    assert_eq!(picked, Some(vec![PathBuf::from("/tmp/photo.png")]));
    assert_eq!(closed.load(Ordering::SeqCst), 0);
}
