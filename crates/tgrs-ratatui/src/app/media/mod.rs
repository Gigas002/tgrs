//! Decoding previews of message media for the chat.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use tgrs_app::bridge::BackendCommand;

use crate::app::{
    action::{Action, PreviewDecodedPayload, PreviewRequest},
    context::AppContext,
};

/// Largest side, in pixels, of previews shown in the chat. They take a few
/// rows, so a small image is enough and keeps the cache small.
const CHAT_PREVIEW_MAX_DIMENSION: u32 = 400;

/// Decodes the image `request` names, or returns what downloads it first;
/// [`file_ready`] goes on from there. [`Action::PreviewDecoded`] has the result.
pub fn load_preview(
    app_context: &Arc<AppContext>,
    request: PreviewRequest,
) -> Option<BackendCommand> {
    if let Some(path) = request.path.clone() {
        decode_in_background(app_context, path.into(), request);
        return None;
    }
    let file_id = request.file_id;
    let mut waiting = app_context.previews_waiting.lock().unwrap();
    let requests = waiting.entry(file_id).or_default();
    requests.push(request);
    // The others wait for the first one's download
    (requests.len() == 1).then(|| BackendCommand::EnsureFileDownloaded {
        file_id,
        path: String::new(),
    })
}

/// Goes on with the previews waiting for `file_id`: downloaded, or why not.
pub fn file_ready(app_context: &Arc<AppContext>, file_id: i32, file: Result<PathBuf, String>) {
    let waiting = app_context
        .previews_waiting
        .lock()
        .unwrap()
        .remove(&file_id);
    for request in waiting.into_iter().flatten() {
        match &file {
            Ok(path) => decode_in_background(app_context, path.clone(), request),
            Err(e) => decoded(app_context, request, Err(e.clone())),
        }
    }
}

fn decode_in_background(app_context: &Arc<AppContext>, path: PathBuf, request: PreviewRequest) {
    let app_context = Arc::clone(app_context);
    tokio::task::spawn_blocking(move || {
        let result = decode(&path, CHAT_PREVIEW_MAX_DIMENSION);
        decoded(&app_context, request, result);
    });
}

fn decoded(
    app_context: &AppContext,
    request: PreviewRequest,
    result: Result<image::DynamicImage, String>,
) {
    let payload = PreviewDecodedPayload { request, result };
    let _ = app_context
        .action_tx()
        .send(Action::PreviewDecoded(payload));
}

/// The image at `path`, scaled down to `max_dimension` on its longer side.
fn decode(path: &Path, max_dimension: u32) -> Result<image::DynamicImage, String> {
    let image = image::open(path).map_err(|e| e.to_string())?;
    if image.width().max(image.height()) <= max_dimension {
        return Ok(image);
    }
    // `thumbnail` keeps the aspect ratio within the bounds
    Ok(image.thumbnail(max_dimension, max_dimension))
}
