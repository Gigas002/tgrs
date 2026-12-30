//! The clipboard of Windows. Its formats are given the names Wayland has for them: copied
//! files are a `text/uri-list`, and images what programs register them as. An image that is
//! only there as a bitmap, as `PrintScreen` leaves it, is a PNG.

use std::path::PathBuf;

use clipboard_win::{Clipboard, EnumFormats, formats, raw};

use crate::files::file_uri;

#[cfg(test)]
mod tests;

/// Copied files.
const URI_LIST: &str = "text/uri-list";

/// How often opening the clipboard is tried while another program has it open.
const ATTEMPTS: usize = 10;

fn open() -> Result<Clipboard, String> {
    Clipboard::new_attempts(ATTEMPTS).map_err(|e| e.to_string())
}

/// The MIME type of the clipboard format registered as `name`: programs use either the MIME
/// type itself or a short name.
fn mime_type(name: &str) -> Option<String> {
    let name = name.to_ascii_lowercase();
    match name.as_str() {
        "png" => Some("image/png".to_owned()),
        "jfif" | "jpeg" | "jpg" => Some("image/jpeg".to_owned()),
        "gif" => Some("image/gif".to_owned()),
        "webp" => Some("image/webp".to_owned()),
        name if name.starts_with("image/") => Some(name.to_owned()),
        _ => None,
    }
}

/// What a bitmap is given as: a PNG, if it can be made into one.
const BITMAP: Option<&str> = if cfg!(feature = "images") {
    Some("image/png")
} else {
    None
};

/// The bytes of a BMP file as those of a PNG.
#[cfg(feature = "images")]
fn png(bmp: &[u8]) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory_with_format(bmp, image::ImageFormat::Bmp)
        .map_err(|e| e.to_string())?;
    let mut png = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

/// Nothing decodes images without the feature.
#[cfg(not(feature = "images"))]
fn png(_: &[u8]) -> Result<Vec<u8>, String> {
    Err("tgrs was built without image support".to_owned())
}

/// `formats` with the bitmap after them, unless there is an image already: Windows makes a
/// bitmap of many of them, which has lost something.
fn with_bitmap(mut formats: Vec<(u32, String)>, bitmap: bool) -> Vec<(u32, String)> {
    let has_image = formats.iter().any(|(_, mime)| mime.starts_with("image/"));
    if let Some(mime) = BITMAP.filter(|_| bitmap && !has_image) {
        formats.push((formats::CF_BITMAP, mime.to_owned()));
    }
    formats
}

/// The formats on the open clipboard that have a MIME type.
fn typed_formats() -> Vec<(u32, String)> {
    let named = EnumFormats::new().filter_map(|format| {
        let mime = if format == formats::CF_HDROP {
            URI_LIST.to_owned()
        } else {
            mime_type(&raw::format_name_big(format)?)?
        };
        Some((format, mime))
    });
    with_bitmap(named.collect(), raw::is_format_avail(formats::CF_BITMAP))
}

/// `files` as a `text/uri-list`.
pub fn uri_list(files: &[PathBuf]) -> String {
    files.iter().map(|file| file_uri(file) + "\r\n").collect()
}

/// The types the clipboard offers, in its order; none when it is empty.
pub fn offered() -> Result<Vec<String>, String> {
    let _open = open()?;
    Ok(typed_formats().into_iter().map(|(_, mime)| mime).collect())
}

/// What is on the clipboard as the type `mime`.
pub fn contents(mime: &str) -> Result<Option<Vec<u8>>, String> {
    let open = open()?;
    let Some((format, _)) = typed_formats()
        .into_iter()
        .find(|(_, offered)| offered == mime)
    else {
        return Ok(None);
    };
    if format == formats::CF_HDROP {
        let files: Vec<PathBuf> =
            clipboard_win::get(formats::FileList).map_err(|e| e.to_string())?;
        return Ok(Some(uri_list(&files).into_bytes()));
    }
    if format == formats::CF_BITMAP {
        let bmp: Vec<u8> = clipboard_win::get(formats::Bitmap).map_err(|e| e.to_string())?;
        // Other programs wait for the clipboard, and a screenshot takes a while
        drop(open);
        return png(&bmp).map(Some);
    }
    clipboard_win::get(formats::RawData(format))
        .map(Some)
        .map_err(|e| e.to_string())
}

/// The text on the clipboard, if there is any.
pub fn text() -> Option<String> {
    let _open = open()
        .inspect_err(|e| tracing::warn!("can't read the clipboard: {e}"))
        .ok()?;
    if !raw::is_format_avail(formats::CF_UNICODETEXT) {
        return None;
    }
    let text: String = clipboard_win::get(formats::Unicode)
        .inspect_err(|e| tracing::warn!("can't read the clipboard: {e}"))
        .ok()?;
    (!text.is_empty()).then_some(text)
}

/// Puts `text` on the clipboard, until something else is.
pub fn set_text(text: String) -> Result<(), String> {
    clipboard_win::set_clipboard_string(&text).map_err(|e| e.to_string())
}

/// Puts raw image bytes of MIME type `mime` (e.g. `image/png`) on the clipboard.
pub fn set_image(bytes: Vec<u8>, mime: &str) -> Result<(), String> {
    let format_name = if mime.eq_ignore_ascii_case("image/png") {
        "PNG"
    } else {
        mime
    };
    let fmt = raw::register_format(format_name)
        .ok_or_else(|| format!("unable to register clipboard format `{format_name}`"))?;
    let _open = open()?;
    raw::set(fmt.get(), &bytes).map_err(|e| e.to_string())
}
