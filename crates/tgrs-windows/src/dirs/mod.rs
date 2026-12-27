//! Windows' directories, under the names Linux has for them.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

/// `lookup` for a program that asks for `HOME` and the XDG base directories: `HOME` is
/// `%USERPROFILE%`, and unless they are set, the configuration is in `%APPDATA%`, data and
/// state in `%LOCALAPPDATA%`.
pub fn as_xdg<F>(lookup: &F) -> impl Fn(&str) -> Option<OsString>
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
