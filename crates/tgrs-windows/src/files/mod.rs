//! Files: what Windows takes their names for, and opening them.

use std::{
    ffi::{OsStr, OsString},
    fs, io,
    path::Path,
};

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
    let name = name.replace(['\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    let name = name.trim_matches([' ', '.']);
    if is_device_name(name) {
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
    let path = path.to_string_lossy().replace('%', "%25");
    format!("file:///{}", path.replace('\\', "/"))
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
pub async fn open_url(url: &str) -> io::Result<()> {
    open(url.into()).await
}

/// Opens the file `path` with the default application.
pub async fn open_file(path: &Path) -> io::Result<()> {
    // Whether it can be read, before Windows shows an error of its own
    drop(fs::File::open(path)?);
    open(path.into()).await
}

/// Reveals `path` in Windows File Explorer (`explorer.exe /select,<path>`).
pub async fn show_in_folder(path: &Path) -> io::Result<()> {
    drop(fs::File::open(path)?);
    let mut arg = OsString::from("/select,");
    arg.push(path.as_os_str());
    tokio::task::spawn_blocking(move || {
        std::process::Command::new("explorer.exe")
            .arg(arg)
            .spawn()
            .map(|_| ())
    })
    .await?
}

/// Hands `target`, a path or a URL, to the program Windows has for it. `that_detached` calls
/// `ShellExecuteExW`; `open::that` would start PowerShell.
async fn open(target: OsString) -> io::Result<()> {
    tokio::task::spawn_blocking(move || open::that_detached(target)).await?
}
