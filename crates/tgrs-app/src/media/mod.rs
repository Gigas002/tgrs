//! Handing media to other programs: opening files with the desktop's default
//! application and saving them to the download directory.

use std::{
    fs, io,
    path::{Path, PathBuf},
};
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

/// What Windows runs, installs, mounts or takes settings and links from, besides
/// [`EXECUTABLE_EXTENSIONS`].
const WINDOWS_EXECUTABLE_EXTENSIONS: &[&str] = &[
    "appinstaller",
    "application",
    "appref-ms",
    "appx",
    "appxbundle",
    "chm",
    "cpl",
    "diagcab",
    "gadget",
    "hlp",
    "hta",
    "img",
    "inf",
    "iso",
    "jse",
    "library-ms",
    "msc",
    "msix",
    "msixbundle",
    "msp",
    "mst",
    "pif",
    "psd1",
    "psm1",
    "pyw",
    "reg",
    "scf",
    "search-ms",
    "settingcontent-ms",
    "theme",
    "url",
    "vbe",
    "vhd",
    "vhdx",
    "wsf",
    "wsh",
    "xll",
];

/// Whether opening `path` could run it as a program.
pub fn is_executable_type(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    // Windows ignores dots and spaces at the end: `a.exe.` is `a.exe`
    let name = if cfg!(windows) {
        name.trim_end_matches(['.', ' '])
    } else {
        name
    };
    let windows: &[&str] = if cfg!(windows) {
        WINDOWS_EXECUTABLE_EXTENSIONS
    } else {
        &[]
    };
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            EXECUTABLE_EXTENSIONS
                .iter()
                .chain(windows)
                .any(|known| known.eq_ignore_ascii_case(ext))
        })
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

/// Opens `url` in the default browser (or mail/phone application) via the
/// XDG desktop portal (`org.freedesktop.portal.OpenURI`).
#[cfg(not(windows))]
pub async fn open_url(url: &str) -> io::Result<()> {
    let uri = ashpd::Uri::parse(url).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            t!("media-invalid-uri", error = e.to_string()),
        )
    })?;
    ashpd::desktop::open_uri::OpenFileRequest::default()
        .send_uri(&uri)
        .await
        .map_err(|e| {
            io::Error::other(t!("media-xdg-portal-openuri-failed", error = e.to_string()))
        })?
        .response()
        .map_err(|e| {
            io::Error::other(t!("media-xdg-portal-openuri-failed", error = e.to_string()))
        })?;
    Ok(())
}

/// Opens `url` in the default browser (or mail/phone application).
#[cfg(windows)]
pub async fn open_url(url: &str) -> io::Result<()> {
    open_in_shell(url.into()).await
}

/// Hands `target`, a path or a URL, to the program Windows has for it. `that_detached` calls
/// `ShellExecuteExW`; `open::that` would start PowerShell.
#[cfg(windows)]
async fn open_in_shell(target: std::ffi::OsString) -> io::Result<()> {
    tokio::task::spawn_blocking(move || open::that_detached(target))
        .await
        .map_err(io::Error::other)?
        .map_err(|e| io::Error::other(t!("media-windows-open-failed", error = e.to_string())))
}

/// Opens `path` with the default application (e.g. mpv for videos, an image
/// viewer for photos): via the XDG desktop portal (`org.freedesktop.portal.OpenURI`), or
/// what Windows has for its type.
/// Programs and scripts are refused: received files must not run with a
/// single key press.
pub async fn open_with_default_app(path: &Path) -> io::Result<()> {
    if is_executable_type(path) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            t!("media-not-opened-program"),
        ));
    }
    let file = fs::File::open(path)?;
    open_file(path, &file).await
}

#[cfg(windows)]
async fn open_file(path: &Path, _: &fs::File) -> io::Result<()> {
    open_in_shell(path.into()).await
}

#[cfg(not(windows))]
async fn open_file(_: &Path, file: &fs::File) -> io::Result<()> {
    ashpd::desktop::open_uri::OpenFileRequest::default()
        .send_file(file)
        .await
        .map_err(|e| {
            io::Error::other(t!(
                "media-xdg-portal-openfile-failed",
                error = e.to_string()
            ))
        })?
        .response()
        .map_err(|e| {
            io::Error::other(t!(
                "media-xdg-portal-openfile-failed",
                error = e.to_string()
            ))
        })?;
    Ok(())
}

/// Copies `source` into `dir` as `file_name`, without replacing existing
/// files: `name.ext` becomes `name (1).ext`, `name (2).ext`, ...
pub fn save_to_dir(source: &Path, dir: &Path, file_name: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let mut input = fs::File::open(source)?;
    let file_name = sanitize_file_name(file_name);
    loop {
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
}

/// A file name that stays inside the target directory: path separators and
/// control characters are replaced, and leading dots and spaces are dropped.
/// On Windows also what it allows in no name, and the names of devices.
pub fn sanitize_file_name(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| {
            let refused = c == '/' || (cfg!(windows) && r#"\:*?"<>|"#.contains(c));
            if c.is_control() || refused { '_' } else { c }
        })
        .collect();
    let sanitized = sanitized.trim_matches([' ', '.']);
    if sanitized.is_empty() {
        "file".to_owned()
    } else if cfg!(windows) && is_device_name(sanitized) {
        format!("_{sanitized}")
    } else {
        sanitized.to_owned()
    }
}

/// Whether Windows takes the file name `name` for a device, whatever its extension: `NUL`,
/// `com1.txt`.
fn is_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_lowercase();
    let numbered = |prefix| {
        stem.strip_prefix(prefix).is_some_and(|rest: &str| {
            let mut chars = rest.chars();
            matches!(chars.next(), Some('1'..='9' | '¹' | '²' | '³')) && chars.next().is_none()
        })
    };
    matches!(
        stem.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) || numbered("com")
        || numbered("lpt")
}

/// `dir/file_name`, or the first `dir/stem (n).ext` that doesn't exist.
pub fn unique_path(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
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
        .find(|candidate| !candidate.exists())
        .expect("an unused file name exists")
}
