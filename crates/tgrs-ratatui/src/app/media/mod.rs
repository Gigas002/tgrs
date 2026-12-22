//! Decoding previews of message media for the chat.

use std::sync::Arc;

use tgrs_tdlib::client::Files;

use crate::app::{
    action::{Action, PreviewDecodedPayload, PreviewRequest},
    context::AppContext,
};

/// Largest side, in pixels, of previews shown in the chat. They take a few
/// rows, so a small image is enough and keeps the cache small.
const CHAT_PREVIEW_MAX_DIMENSION: u32 = 400;

/// Downloads (unless the request has a path) and decodes a preview image, then
/// sends [`Action::PreviewDecoded`]. Large images are downscaled to
/// 400 pixels on their longer side.
pub fn load_preview(app_context: &Arc<AppContext>, files: Files, request: PreviewRequest) {
    let action_tx = app_context.action_tx().clone();
    tokio::spawn(async move {
        let path = match request.path.clone() {
            Some(path) => Ok(path),
            None => files.download(request.file_id).await.map_err(|e| e.message),
        };
        let result = match path {
            Ok(path) => {
                tokio::task::spawn_blocking(move || decode(&path, CHAT_PREVIEW_MAX_DIMENSION))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            }
            Err(e) => Err(e),
        };
        let payload = PreviewDecodedPayload { request, result };
        let _ = action_tx.send(Action::PreviewDecoded(payload));
    });
}

fn decode(path: &str, max_dimension: u32) -> Result<image::DynamicImage, String> {
    let image = image::open(path).map_err(|e| e.to_string())?;
    if image.width().max(image.height()) <= max_dimension {
        return Ok(image);
    }
    // `thumbnail` keeps the aspect ratio within the bounds
    Ok(image.thumbnail(max_dimension, max_dimension))
}
