//! Windows' directories, under the names Linux has for them.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

/// The base directories of the user, in which programs have their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseDirs {
    /// The home directory.
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME` or `%APPDATA%`.
    pub config_home: PathBuf,
    /// `$XDG_DATA_HOME` or `%LOCALAPPDATA%`.
    pub data_home: PathBuf,
    /// `$XDG_STATE_HOME` or `%LOCALAPPDATA%`.
    pub state_home: PathBuf,
    /// `$XDG_DOWNLOAD_DIR`, fallback `%USERPROFILE%\Downloads`.
    pub download_dir: PathBuf,
}

impl BaseDirs {
    /// The directories an environment `lookup` gives, e.g. `std::env::var_os`; none without a
    /// profile.
    pub fn from_lookup<F>(lookup: &F) -> Option<Self>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let lookup = as_xdg(lookup);
        let dir = |var| {
            lookup(var)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let home = dir("HOME")?;
        Some(Self {
            config_home: dir("XDG_CONFIG_HOME")?,
            data_home: dir("XDG_DATA_HOME")?,
            state_home: dir("XDG_STATE_HOME")?,
            download_dir: dir("XDG_DOWNLOAD_DIR").unwrap_or_else(|| home.join("Downloads")),
            home,
        })
    }
}

/// `$XDG_CACHE_HOME`, if it is set: Windows has no directory only for caches but the temporary
/// one.
pub fn cache_home<F>(lookup: &F) -> Option<PathBuf>
where
    F: Fn(&str) -> Option<OsString>,
{
    lookup("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// `lookup` for a program that asks for `HOME` and the XDG base directories: `HOME` is
/// `%USERPROFILE%`, and unless they are set, the configuration is in `%APPDATA%`, data and
/// state in `%LOCALAPPDATA%`.
fn as_xdg<F>(lookup: &F) -> impl Fn(&str) -> Option<OsString>
where
    F: Fn(&str) -> Option<OsString>,
{
    let absolute = |var: &str| lookup(var).filter(|path| Path::new(path).is_absolute());
    move |var| {
        let home = || absolute("USERPROFILE").or_else(|| absolute("HOME"));
        let known = |folder: &str, in_home: &str| {
            absolute(var)
                .or_else(|| absolute(folder))
                .or_else(|| Some(PathBuf::from(home()?).join(in_home).into()))
        };
        match var {
            "HOME" => home(),
            "XDG_CONFIG_HOME" => known("APPDATA", r"AppData\Roaming"),
            "XDG_DATA_HOME" | "XDG_STATE_HOME" => known("LOCALAPPDATA", r"AppData\Local"),
            _ => lookup(var),
        }
    }
}
