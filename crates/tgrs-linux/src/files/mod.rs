//! Files: which are programs, what their names can be, and opening them, through the XDG desktop
//! portal (`org.freedesktop.portal.OpenURI`).

use std::{ffi::OsStr, fs, io, path::Path};

use ashpd::desktop::open_uri::OpenFileRequest;
use tgrs_i18n::t;

#[cfg(test)]
mod tests;

/// Extensions of programs, scripts and installers, which the default
/// application may run instead of showing.
const EXECUTABLE_EXTENSIONS: &[&str] = &[
    "apk",
    "appimage",
    "bash",
    "bat",
    "bin",
    "cmd",
    "com",
    "csh",
    "deb",
    "desktop",
    "exe",
    "fish",
    "flatpak",
    "flatpakref",
    "jar",
    "js",
    "ksh",
    "lnk",
    "msi",
    "pl",
    "ps1",
    "py",
    "rb",
    "rpm",
    "run",
    "scr",
    "sh",
    "snap",
    "vbs",
    "zsh",
];

/// Whether opening `path` could run it as a program.
pub fn is_executable_type(path: &Path) -> bool {
    path.extension().and_then(OsStr::to_str).is_some_and(|ext| {
        EXECUTABLE_EXTENSIONS
            .iter()
            .any(|known| known.eq_ignore_ascii_case(ext))
    })
}

/// `name` as it is: Linux forbids only the `/`, which tgrs replaces on every system.
pub fn allowed_name(name: &str) -> String {
    name.to_owned()
}

/// The path in a `file://` URI, which is as it stands there. None if it isn't absolute: then
/// the file is on another computer.
pub fn uri_path(path: &str) -> Option<&str> {
    path.starts_with('/').then_some(path)
}

/// Allowed schemes for [`open_url`].
const ALLOWED_URL_SCHEMES: &[&str] = &["http", "https", "mailto", "tel", "tg"];

/// Opens `url` in the default browser (or mail/phone application).
pub async fn open_url(url: &str) -> io::Result<()> {
    let scheme = url.split_once(':').map(|(s, _)| s).unwrap_or("");
    if !ALLOWED_URL_SCHEMES
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(scheme))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            t!(
                "media-invalid-uri",
                error = format!("disallowed scheme `{scheme}`")
            ),
        ));
    }
    let uri = ashpd::Uri::parse(url).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            t!("media-invalid-uri", error = e.to_string()),
        )
    })?;
    let failed = |e: ashpd::Error| {
        io::Error::other(t!("media-xdg-portal-openuri-failed", error = e.to_string()))
    };
    let request = OpenFileRequest::default().send_uri(&uri).await;
    request.map_err(failed)?.response().map_err(failed)
}

/// Opens the file `path` with the default application (e.g. mpv for videos, an image viewer
/// for photos).
pub async fn open_file(path: &Path) -> io::Result<()> {
    let file = fs::File::open(path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    let failed = |e: ashpd::Error| {
        io::Error::other(t!(
            "media-xdg-portal-openfile-failed",
            error = e.to_string()
        ))
    };
    let request = OpenFileRequest::default().send_file(&file).await;
    request.map_err(failed)?.response().map_err(failed)
}

/// Reveals `path` in the desktop file manager via XDG Desktop Portal `OpenDirectory`.
pub async fn show_in_folder(path: &Path) -> io::Result<()> {
    let file = fs::File::open(path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    let failed = |e: ashpd::Error| {
        io::Error::other(t!(
            "media-xdg-portal-openfile-failed",
            error = e.to_string()
        ))
    };
    let request = ashpd::desktop::open_uri::OpenDirectoryRequest::default()
        .send(&file)
        .await;
    request.map_err(failed)?.response().map_err(failed)
}
