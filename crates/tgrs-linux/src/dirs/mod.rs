//! The XDG base directories.

use std::{ffi::OsString, path::PathBuf};

#[cfg(test)]
mod tests;

/// The base directories of the user, in which programs have their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseDirs {
    /// The home directory.
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME`, fallback `~/.config`.
    pub config_home: PathBuf,
    /// `$XDG_DATA_HOME`, fallback `~/.local/share`.
    pub data_home: PathBuf,
    /// `$XDG_STATE_HOME`, fallback `~/.local/state`.
    pub state_home: PathBuf,
    /// `$XDG_DOWNLOAD_DIR`, fallback `~/Downloads`.
    pub download_dir: PathBuf,
}

impl BaseDirs {
    /// The directories an environment `lookup` gives, e.g. `std::env::var_os`; none without
    /// `$HOME`.
    ///
    /// Per the spec, empty or relative values are ignored and the fallback is used.
    pub fn from_lookup<F>(lookup: &F) -> Option<Self>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let home = absolute_var(lookup, "HOME")?;
        let base =
            |var, fallback: &str| absolute_var(lookup, var).unwrap_or_else(|| home.join(fallback));

        Some(Self {
            config_home: base("XDG_CONFIG_HOME", ".config"),
            data_home: base("XDG_DATA_HOME", ".local/share"),
            state_home: base("XDG_STATE_HOME", ".local/state"),
            download_dir: base("XDG_DOWNLOAD_DIR", "Downloads"),
            home,
        })
    }
}

/// `$XDG_CACHE_HOME`, fallback `~/.cache`; none without either.
pub fn cache_home<F>(lookup: &F) -> Option<PathBuf>
where
    F: Fn(&str) -> Option<OsString>,
{
    absolute_var(lookup, "XDG_CACHE_HOME")
        .or_else(|| Some(absolute_var(lookup, "HOME")?.join(".cache")))
}

fn absolute_var<F>(lookup: &F, var: &str) -> Option<PathBuf>
where
    F: Fn(&str) -> Option<OsString>,
{
    lookup(var)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}
