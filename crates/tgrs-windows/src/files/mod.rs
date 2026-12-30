//! Files: what Windows takes their names for, and opening them.

use std::{ffi::OsStr, io, path::Path};
#[cfg(windows)]
use std::{ffi::OsString, fs};

#[cfg(test)]
mod tests;

/// What Windows runs, installs, mounts or takes settings and links from, and shell scripts,
/// which Git for Windows can run.
const EXECUTABLE_EXTENSIONS: &[&str] = &[
    "appinstaller",
    "application",
    "appref-ms",
    "appx",
    "appxbundle",
    "bash",
    "bat",
    "chm",
    "cmd",
    "com",
    "cpl",
    "diagcab",
    "exe",
    "gadget",
    "hlp",
    "hta",
    "img",
    "inf",
    "iso",
    "jar",
    "js",
    "jse",
    "library-ms",
    "lnk",
    "msc",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "mst",
    "pif",
    "pl",
    "ps1",
    "psd1",
    "psm1",
    "py",
    "pyw",
    "rb",
    "reg",
    "scf",
    "scr",
    "search-ms",
    "settingcontent-ms",
    "sh",
    "theme",
    "url",
    "vbe",
    "vbs",
    "vhd",
    "vhdx",
    "wsf",
    "wsh",
    "xll",
];

/// Whether opening `path` could run it as a program.
pub fn is_executable_type(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    // Dots and spaces at the end are ignored: `a.exe.` is `a.exe`
    Path::new(name.trim_end_matches(['.', ' ']))
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| {
            EXECUTABLE_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(ext))
        })
}

/// `name` without the characters that no file name can have, and not one Windows takes for a
/// device.
pub fn allowed_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() {
        "file".to_owned()
    } else if is_device_name(name) {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

/// Whether the file name `name` is a device, whatever its extension: `NUL`, `com1.txt`.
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

/// The path of a local file as a `file://` URI.
pub(crate) fn file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let (prefix, rest) = if let Some(unc) = raw.strip_prefix(r"\\") {
        ("file://", unc)
    } else {
        ("file:///", raw.as_ref())
    };
    let mut out = String::with_capacity(prefix.len() + rest.len());
    out.push_str(prefix);
    for ch in rest.chars() {
        match ch {
            '\\' => out.push('/'),
            '%' => out.push_str("%25"),
            '#' => out.push_str("%23"),
            '?' => out.push_str("%3F"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            c => out.push(c),
        }
    }
    out
}

/// Allowed URL schemes for [`open_url`]. Refusing arbitrary schemes prevents
/// `ShellExecuteExW` from executing local paths, UNC shares, or dangerous protocol handlers.
const ALLOWED_URL_SCHEMES: &[&str] = &["http", "https", "mailto", "tel", "tg"];

/// Verifies `url` has an allowed web/mail/phone/Telegram scheme and no control characters.
pub(crate) fn validate_open_url(url: &str) -> io::Result<()> {
    if url.is_empty()
        || url.starts_with('-')
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("refusing invalid URL: {url:?}"),
        ));
    }
    let scheme = if let Some((s, rest)) = url.split_once("://") {
        (!rest.is_empty()).then_some(s)
    } else if let Some((s, rest)) = url.split_once(':') {
        // Only opaque schemes without `://`: mailto:, tel:, tg:
        (["mailto", "tel", "tg"]
            .iter()
            .any(|k| k.eq_ignore_ascii_case(s))
            && !rest.is_empty())
        .then_some(s)
    } else {
        None
    };
    if scheme.is_some_and(|s| {
        ALLOWED_URL_SCHEMES
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(s))
    }) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("refusing URL with disallowed scheme: {url:?}"),
        ))
    }
}

/// The path in a `file://` URI without the slash before the drive: `/C:/a.jpg` is
/// `C:/a.jpg`. None without a drive.
pub fn uri_path(path: &str) -> Option<&str> {
    match path.as_bytes() {
        [b'/', drive, b':', b'/', ..] if drive.is_ascii_alphabetic() => Some(&path[1..]),
        _ => None,
    }
}

/// Opens `url` in the default browser (or mail/phone application).
#[cfg(windows)]
pub async fn open_url(url: &str) -> io::Result<()> {
    validate_open_url(url)?;
    open(url.into()).await
}

/// Opens the file `path` with the default application.
#[cfg(windows)]
pub async fn open_file(path: &Path) -> io::Result<()> {
    // Whether it can be read, before Windows shows an error of its own
    fs::File::open(path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    open(path.into()).await
}

/// Reveals `path` in Windows File Explorer (`explorer.exe /select,"<path>"`).
#[cfg(windows)]
pub async fn show_in_folder(path: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    fs::metadata(path).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    let mut arg = OsString::from("/select,\"");
    let escaped = path.to_string_lossy().replace('"', "");
    arg.push(escaped);
    arg.push("\"");
    tokio::task::spawn_blocking(move || {
        std::process::Command::new("explorer.exe")
            .raw_arg(arg)
            .spawn()
            .map(|_| ())
    })
    .await?
}

/// Hands `target`, a path or a URL, to the program Windows has for it. `that_detached` calls
/// `ShellExecuteExW`; `open::that` would start PowerShell.
#[cfg(windows)]
async fn open(target: OsString) -> io::Result<()> {
    tokio::task::spawn_blocking(move || open::that_detached(target)).await?
}
