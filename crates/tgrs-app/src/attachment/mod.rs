//! Files attached to the prompt: dropped on the terminal, which pastes their
//! paths, or an image pasted from the clipboard.

use std::path::{Path, PathBuf};
use tgrs_i18n::t;

use crate::clipboard;

/// The files in a paste that is nothing but paths of existing files, as
/// terminals paste them when files are dropped on the window: separated by
/// spaces or lines, quoted or with escaped spaces, or as `file://` URIs.
/// None for any other paste, which is typed as text.
pub fn dropped_files(paste: &str) -> Option<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = split_words(paste.trim())?
        .iter()
        .map(|word| to_path(word))
        .collect::<Option<_>>()?;
    let all_files = !paths.is_empty() && paths.iter().all(|path| path.is_file());
    all_files.then_some(paths)
}

/// Splits like a shell: on unquoted whitespace, with `'…'`, `"…"` and `\x`.
/// None for an unterminated quote.
fn split_words(text: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => word.push(chars.next()?),
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                in_word = true;
            }
            (None, '\\') => {
                word.push(chars.next()?);
                in_word = true;
            }
            (None, c) if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            (None, c) => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if quote.is_some() {
        return None;
    }
    if in_word {
        words.push(word);
    }
    Some(words)
}

/// An absolute path, a `~/` one or a local `file://` URI as a path.
fn to_path(word: &str) -> Option<PathBuf> {
    if word.starts_with("file://") {
        return crate::file_chooser::file_uri_path(word);
    }
    if let Some(rest) = word.strip_prefix("~/") {
        return std::env::var_os("HOME").map(|home| Path::new(&home).join(rest));
    }
    word.starts_with('/').then(|| PathBuf::from(word))
}

/// The names of `paths` for the prompt's title, e.g. `a.jpg, b.pdf`.
pub fn names(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| {
            path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into(),
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The clipboard's image types tgrs takes, in order of preference, with the
/// extension of the saved file. Formats TDLib sends as they are come first;
/// a JPEG XL is converted when sent as a photo.
const CLIPBOARD_IMAGES: [(&str, &str); 5] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/webp", "webp"),
    ("image/jxl", "jxl"),
    ("image/gif", "gif"),
];

/// Copied files, as file managers put them on the clipboard.
const URI_LIST: &str = "text/uri-list";

/// What to paste from a clipboard that offers the `offered` types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardPick {
    /// Copied files: `text/uri-list`.
    Files,
    /// An image of this MIME type, saved with this extension.
    Image(&'static str, &'static str),
}

/// The types to try, best first: copied files, then an image. A file
/// manager may offer an icon or a thumbnail next to the files, so files win.
pub fn clipboard_picks<S: AsRef<str>>(offered: &[S]) -> Vec<ClipboardPick> {
    let offers = |mime: &str| {
        offered
            .iter()
            .any(|o| o.as_ref().eq_ignore_ascii_case(mime))
    };
    let files = offers(URI_LIST).then_some(ClipboardPick::Files);
    let images = CLIPBOARD_IMAGES
        .iter()
        .filter(|(mime, _)| offers(mime))
        .map(|&(mime, ext)| ClipboardPick::Image(mime, ext));
    files.into_iter().chain(images).collect()
}

/// The local files in a `text/uri-list`: one URI a line, `#` comments. None
/// unless every URI is an existing local file: a copied link isn't a file.
pub fn uri_list_files(list: &str) -> Option<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = list
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(crate::file_chooser::file_uri_path)
        .collect::<Option<_>>()?;
    let all_files = !paths.is_empty() && paths.iter().all(|path| path.is_file());
    all_files.then_some(paths)
}

/// The files to attach from the clipboard: copied files as they are, or the
/// image on it saved in the temporary directory, in the format it was
/// copied in. Why not otherwise.
pub fn clipboard_attachments() -> Result<Vec<PathBuf>, String> {
    let unreadable = |error: String| t!("attachment-not-read", error = error);
    for pick in clipboard_picks(&clipboard::offered().map_err(unreadable)?) {
        let mime = match pick {
            ClipboardPick::Files => URI_LIST,
            ClipboardPick::Image(mime, _) => mime,
        };
        let Some(bytes) = clipboard::contents(mime).map_err(unreadable)? else {
            continue;
        };
        match pick {
            ClipboardPick::Files => {
                if let Some(files) = uri_list_files(&String::from_utf8_lossy(&bytes)) {
                    return Ok(files);
                }
            }
            ClipboardPick::Image(_, ext) => return save_pasted(&bytes, ext).map(|path| vec![path]),
        }
    }
    Err(t!("attachment-empty").to_owned())
}

static CLIPBOARD_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Saves `bytes` of a pasted image as `clipboard-<time>-<seq>.<ext>` in a
/// user-private cache directory.
fn save_pasted(bytes: &[u8], ext: &str) -> Result<PathBuf, String> {
    let dir = crate::platform::dirs::cache_home(&|k| std::env::var_os(k))
        .map(|cache| cache.join("tgrs").join("clipboard"))
        .unwrap_or_else(|| std::env::temp_dir().join("tgrs-clipboard"));
    std::fs::create_dir_all(&dir).map_err(|e| t!("attachment-not-saved", error = e.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let seq = CLIPBOARD_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = dir.join(format!("clipboard-{stamp}-{seq}.{ext}"));
    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts
            .open(&path)
            .map_err(|e| t!("attachment-not-saved", error = e.to_string()))?;
        f.write_all(bytes)
            .map_err(|e| t!("attachment-not-saved", error = e.to_string()))?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests;
