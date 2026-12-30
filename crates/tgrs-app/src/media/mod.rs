//! Handing media to other programs: opening files with the desktop's default
//! application and saving them to the download directory.

use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tgrs_i18n::t;

use crate::platform::files;

#[cfg(test)]
mod tests;

/// Whether opening `path` could run it as a program.
pub fn is_executable_type(path: &Path) -> bool {
    files::is_executable_type(path)
}

/// Schemes of links from messages that are opened. Others, like `file:` or
/// custom handlers, could open local files or start programs.
const URL_SCHEMES: &[&str] = &["http", "https", "mailto", "tel", "tg"];

/// What to open for a link in a message: bare domains get `https://`, e-mail
/// addresses `mailto:` and phone numbers `tel:`. `None` when the link has
/// another scheme or isn't a single address.
pub fn link_url(target: &str) -> Option<String> {
    let target = target.trim();
    if target.is_empty() || target.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return phone_url(target);
    }
    if let Some((scheme, _)) = target.split_once("://") {
        return URL_SCHEMES
            .iter()
            .any(|known| known.eq_ignore_ascii_case(scheme))
            .then(|| target.to_owned());
    }
    if let Some((scheme, rest)) = target.split_once(':')
        && !scheme.is_empty()
        && scheme.chars().all(|c| c.is_ascii_alphabetic())
    {
        // `scheme:...` without `//`, like `mailto:` or `javascript:`
        let known = ["mailto", "tel", "tg"]
            .iter()
            .any(|known| known.eq_ignore_ascii_case(scheme));
        return (known && !rest.is_empty()).then(|| target.to_owned());
    }
    if target.contains('@') && !target.contains('/') {
        return Some(format!("mailto:{target}"));
    }
    if let Some(phone) = phone_url(target) {
        return Some(phone);
    }
    // A bare domain; `-` first could be read as an option by the opener
    (!target.starts_with('-')).then(|| format!("https://{target}"))
}

/// `tel:` for phone numbers like `+1 (555) 010-99`.
fn phone_url(target: &str) -> Option<String> {
    let digits = target.chars().filter(char::is_ascii_digit).count();
    let only_phone_chars = target
        .chars()
        .all(|c| c.is_ascii_digit() || " +-().".contains(c));
    (digits >= 3 && only_phone_chars).then(|| {
        let number: String = target
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '+')
            .collect();
        format!("tel:{number}")
    })
}

/// Opens `url` in the default browser (or mail/phone application).
pub async fn open_url(url: &str) -> io::Result<()> {
    files::open_url(url).await
}

/// Opens `path` with the default application (e.g. mpv for videos, an image
/// viewer for photos). Programs and scripts are refused: received files must
/// not run with a single key press.
pub async fn open_with_default_app(path: &Path) -> io::Result<()> {
    if is_executable_type(path) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            t!("media-not-opened-program"),
        ));
    }
    files::open_file(path).await
}

/// Reveals `path` in the system file manager (XDG `OpenDirectory` on Linux,
/// `explorer /select` on Windows).
pub async fn show_in_folder(path: &Path) -> io::Result<()> {
    files::show_in_folder(path).await
}

/// Maximum image size read into memory for [`copy_image_to_clipboard`] (64 MiB).
const MAX_CLIPBOARD_IMAGE_BYTES: u64 = 64 * 1024 * 1024;

/// Copies an image file at `path` onto the system clipboard with an inferred MIME type.
pub fn copy_image_to_clipboard(path: &Path) -> io::Result<()> {
    let meta = fs::metadata(path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}: not a regular file", path.display()),
        ));
    }
    if meta.len() > MAX_CLIPBOARD_IMAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{}: image exceeds {} MiB clipboard limit",
                path.display(),
                MAX_CLIPBOARD_IMAGE_BYTES / (1024 * 1024)
            ),
        ));
    }
    let bytes =
        fs::read(path).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/png",
    };
    crate::clipboard::set_image(bytes, mime).map_err(io::Error::other)
}

/// Copies `source` into `dir` as `file_name`, without replacing existing
/// files: `name.ext` becomes `name (1).ext`, `name (2).ext`, ...
pub fn save_to_dir(source: &Path, dir: &Path, file_name: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let mut input = fs::File::open(source)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", source.display())))?;
    let file_name = sanitize_file_name(file_name);
    for _ in 0..10_000 {
        let dest = unique_path(dir, &file_name);
        // `create_new` fails instead of replacing a file created meanwhile
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)
        {
            Ok(mut output) => {
                if let Err(e) = io::copy(&mut input, &mut output) {
                    drop(output);
                    let _ = fs::remove_file(&dest);
                    return Err(e);
                }
                return Ok(dest);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "couldn't allocate a unique file name for `{file_name}` in {}",
            dir.display()
        ),
    ))
}

/// A file name that stays inside the target directory: path separators and
/// control characters are replaced, and leading dots and spaces are dropped.
pub fn sanitize_file_name(name: &str) -> String {
    let name = files::allowed_name(name);
    let sanitized: String = name
        .chars()
        .map(|c| if c.is_control() || c == '/' { '_' } else { c })
        .collect();
    let sanitized = sanitized.trim_matches([' ', '.']);
    if sanitized.is_empty() {
        "file".to_owned()
    } else {
        sanitized.to_owned()
    }
}

/// `dir/file_name`, or the first `dir/stem (n).ext` that doesn't exist (including symlinks).
pub fn unique_path(dir: &Path, file_name: &str) -> PathBuf {
    let is_unused = |p: &Path| {
        matches!(
            fs::symlink_metadata(p),
            Err(ref e) if e.kind() == io::ErrorKind::NotFound
        )
    };
    let candidate = dir.join(file_name);
    if is_unused(&candidate) {
        return candidate;
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .map_or(file_name.into(), |stem| stem.to_string_lossy());
    let extension = path
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy()))
        .unwrap_or_default();
    (1..)
        .map(|n| dir.join(format!("{stem} ({n}){extension}")))
        .find(|candidate| is_unused(candidate))
        .expect("an unused file name exists")
}
