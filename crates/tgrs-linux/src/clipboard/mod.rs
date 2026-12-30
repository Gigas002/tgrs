//! The clipboard, through the data-control protocol of Wayland compositors (Hyprland, niri,
//! KWin, sway, COSMIC): it works without a window, so a terminal can use it too.

use std::io::Read;

use wl_clipboard_rs::{copy, paste};

/// What is on the clipboard as `mime`; nothing if it isn't offered.
fn read(mime: paste::MimeType<'_>) -> Result<Option<Vec<u8>>, String> {
    use paste::{ClipboardType, Error, Seat};
    let (mut pipe, _) = match paste::get_contents(ClipboardType::Regular, Seat::Unspecified, mime) {
        Ok(contents) => contents,
        Err(Error::ClipboardEmpty | Error::NoSeats | Error::NoMimeType) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = Vec::new();
    pipe.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    Ok(Some(bytes))
}

/// The types the clipboard offers, in its order; none when it is empty.
pub fn offered() -> Result<Vec<String>, String> {
    use paste::{ClipboardType, Error, Seat};
    match paste::get_mime_types_ordered(ClipboardType::Regular, Seat::Unspecified) {
        Ok(offered) => Ok(offered),
        Err(Error::ClipboardEmpty | Error::NoSeats) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// What is on the clipboard as the type `mime`.
pub fn contents(mime: &str) -> Result<Option<Vec<u8>>, String> {
    read(paste::MimeType::Specific(mime))
}

/// The text on the clipboard, if there is any.
pub fn text() -> Option<String> {
    let bytes = read(paste::MimeType::Text)
        .inspect_err(|e| tracing::warn!("can't read the clipboard: {e}"))
        .ok()??;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    (!text.is_empty()).then_some(text)
}

/// Puts `text` on the clipboard, until something else is or the program ends.
pub fn set_text(text: String) -> Result<(), String> {
    let source = copy::Source::Bytes(text.into_bytes().into());
    copy::Options::new()
        .copy(source, copy::MimeType::Text)
        .map_err(|e| e.to_string())
}

/// Puts raw image bytes of MIME type `mime` (e.g. `image/png`) on the clipboard.
pub fn set_image(bytes: Vec<u8>, mime: &str) -> Result<(), String> {
    let source = copy::Source::Bytes(bytes.into());
    copy::Options::new()
        .copy(source, copy::MimeType::Specific(mime.to_owned()))
        .map_err(|e| e.to_string())
}
