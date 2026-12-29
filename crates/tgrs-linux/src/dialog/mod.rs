//! The desktop's own file dialog, through the XDG desktop portal
//! (`org.freedesktop.portal.FileChooser`) on the session D-Bus: KDE, COSMIC and wlroots desktops
//! each show theirs.
//!
//! Calls `FileChooser.OpenFile` and subscribes to `Request.Response` directly via `ashpd::zbus`
//! instead of `ashpd`'s high-level `SelectedFiles::open_file().send()`, because `send()` awaits
//! the `Response` signal before returning the `Request` handle, leaving no way to invoke
//! `org.freedesktop.portal.Request.Close` while the dialog is open on screen.

use std::{
    collections::HashMap,
    future::{Future, poll_fn},
    io,
    path::PathBuf,
    pin::Pin,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use ashpd::zbus::{
    self,
    export::futures_core::Stream,
    proxy::{CacheProperties, SignalStream},
    wire::{OwnedObjectPath, OwnedVariant, Variant},
};

#[cfg(test)]
mod tests;

/// How often `stop` is checked while the dialog is open.
const POLL: Duration = Duration::from_millis(200);
/// Counter for distinct per-request XDG portal handle tokens.
static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

fn next_handle_token() -> String {
    let seq = NEXT_TOKEN.fetch_add(1, Ordering::Relaxed);
    format!("tgrs_{}_{}", std::process::id(), seq)
}

const DESKTOP_DESTINATION: &str = "org.freedesktop.portal.Desktop";
const DESKTOP_PATH: &str = "/org/freedesktop/portal/desktop";
const FILE_CHOOSER_INTERFACE: &str = "org.freedesktop.portal.FileChooser";
const REQUEST_INTERFACE: &str = "org.freedesktop.portal.Request";
const REQUEST_PATH_PREFIX: &str = "/org/freedesktop/portal/desktop/request";

/// Portal `Response` status code for a completed interaction.
const RESPONSE_SUCCESS: u32 = 0;
/// Portal `Response` status code when the user cancelled the dialog.
const RESPONSE_CANCELLED: u32 = 1;

/// Maps bus/portal-availability errors to [`io::ErrorKind::Unsupported`] so callers fall back
/// cleanly when no session bus or file chooser portal exists.
fn bus_error(e: impl std::error::Error + Send + Sync + 'static) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, e)
}

/// Predicts the XDG desktop portal `Request` object path for `unique_name` and `token`.
fn request_path(unique_name: &str, token: &str) -> io::Result<OwnedObjectPath> {
    let sender = unique_name.trim_start_matches(':').replace('.', "_");
    let path = format!("{REQUEST_PATH_PREFIX}/{sender}/{token}");
    OwnedObjectPath::try_from(path).map_err(bus_error)
}

/// Decodes a `org.freedesktop.portal.Request.Response` payload `(u32, a{sv})`.
///
/// Returns `Ok(Some(uris))` on success, `Ok(None)` when the user cancelled, and
/// `Err(io::ErrorKind::Other)` on any other portal failure.
fn decode_response(
    status: u32,
    mut results: HashMap<String, OwnedVariant>,
) -> io::Result<Option<Vec<String>>> {
    match status {
        RESPONSE_SUCCESS => {
            let uris = match results.remove("uris") {
                Some(value) => Vec::<String>::try_from(value).map_err(io::Error::other)?,
                None => Vec::new(),
            };
            Ok(Some(uris))
        }
        RESPONSE_CANCELLED => Ok(None),
        other => Err(io::Error::other(format!(
            "file chooser portal returned status {other}"
        ))),
    }
}

/// An open portal request whose `Response` signal can be awaited or cancelled via `Request.Close`.
trait PortalRequest {
    fn next_response(&mut self) -> impl Future<Output = io::Result<Option<Vec<String>>>>;
    fn close(&self) -> impl Future<Output = ()>;
}

struct DesktopRequest {
    proxy: zbus::Proxy<'static>,
    stream: SignalStream<'static>,
}

impl PortalRequest for DesktopRequest {
    async fn next_response(&mut self) -> io::Result<Option<Vec<String>>> {
        let message = poll_fn(|cx| Pin::new(&mut self.stream).poll_next(cx))
            .await
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    "portal request signal stream closed without a response",
                )
            })?;
        let (status, results): (u32, HashMap<String, OwnedVariant>) =
            message.body().deserialize().map_err(io::Error::other)?;
        decode_response(status, results)
    }

    async fn close(&self) {
        if let Err(err) = self.proxy.call_method("Close", &()).await {
            tracing::debug!("failed to close file chooser portal request: {err}");
        }
    }
}

async fn build_request_proxy(
    connection: &zbus::Connection,
    path: OwnedObjectPath,
) -> io::Result<zbus::Proxy<'static>> {
    zbus::proxy::Builder::new(connection)
        .destination(DESKTOP_DESTINATION)
        .path(path)
        .interface(REQUEST_INTERFACE)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .map_err(bus_error)
}

async fn open_file_request(title: &str) -> io::Result<DesktopRequest> {
    let connection = zbus::Connection::session().await.map_err(bus_error)?;
    let unique_name = connection
        .unique_name()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::Unsupported,
                "D-Bus session connection has no unique name",
            )
        })?
        .as_str()
        .to_owned();

    let token = next_handle_token();
    let predicted = request_path(&unique_name, &token)?;

    // Subscribe to `Response` before calling `OpenFile`, per the XDG portal specification,
    // so a fast response cannot race ahead of our signal match rule.
    let mut proxy = build_request_proxy(&connection, predicted.clone()).await?;
    let mut stream = proxy.receive_signal("Response").await.map_err(bus_error)?;

    let chooser: zbus::Proxy<'static> = zbus::proxy::Builder::new(&connection)
        .destination(DESKTOP_DESTINATION)
        .path(DESKTOP_PATH)
        .interface(FILE_CHOOSER_INTERFACE)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .map_err(bus_error)?;

    let mut options: HashMap<&str, Variant<'_>> = HashMap::new();
    options.insert("handle_token", Variant::from(token.as_str()));
    options.insert("multiple", Variant::from(true));
    options.insert("modal", Variant::from(true));

    let reply = chooser
        .call_method("OpenFile", &("", title, options))
        .await
        .map_err(bus_error)?;
    let handle: OwnedObjectPath = reply.body().deserialize().map_err(bus_error)?;

    // Older portals could return a handle path different from the predicted one; follow it so
    // `Close` always targets the live request object.
    if handle != predicted {
        proxy = build_request_proxy(&connection, handle).await?;
        stream = proxy.receive_signal("Response").await.map_err(bus_error)?;
    }

    Ok(DesktopRequest { proxy, stream })
}

async fn pick_files_with<R: PortalRequest>(
    mut request: R,
    poll: Duration,
    stop: impl Fn() -> bool,
    to_path: impl Fn(&str) -> Option<PathBuf>,
) -> io::Result<Option<Vec<PathBuf>>> {
    if stop() {
        request.close().await;
        return Ok(None);
    }

    let cancelled = {
        let mut response = std::pin::pin!(request.next_response());
        loop {
            tokio::select! {
                answer = &mut response => {
                    return Ok(answer?.map(|uris| {
                        uris.iter().filter_map(|uri| to_path(uri)).collect()
                    }));
                }
                () = tokio::time::sleep(poll) => {
                    if stop() {
                        break true;
                    }
                }
            }
        }
    };

    if cancelled {
        request.close().await;
    }
    Ok(None)
}

/// Shows the dialog titled `title` to pick files, several at once, and waits for the answer:
/// none if it was closed. The portal answers with URIs, of which those `to_path` makes a path
/// of are kept. Gives up, closing the dialog through `org.freedesktop.portal.Request.Close`,
/// once `stop` says so.
///
/// The error's kind is [`io::ErrorKind::Unsupported`] when the desktop has no file dialog.
pub async fn pick_files(
    title: &str,
    stop: impl Fn() -> bool,
    to_path: impl Fn(&str) -> Option<PathBuf>,
) -> io::Result<Option<Vec<PathBuf>>> {
    if stop() {
        return Ok(None);
    }
    let request = open_file_request(title).await?;
    pick_files_with(request, POLL, stop, to_path).await
}
