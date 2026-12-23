//! What the title bar says, from the version and who is signed in.

use tgrs_i18n::t;

/// The title bar's line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleBarVm {
    /// The program and its version.
    pub title: String,
    /// Who is signed in.
    pub status: Status,
}

/// Who is signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Signed in.
    Connected {
        /// What comes before the name.
        label: String,
        /// The name.
        name: String,
    },
    /// Not known yet: what to say meanwhile.
    Loading(String),
}

/// The line for `version`, with `my_name` once it's known.
pub fn build(version: &str, my_name: Option<&str>) -> TitleBarVm {
    TitleBarVm {
        title: format!("tgrs - v{version}"),
        status: match my_name {
            Some(name) => Status::Connected {
                label: t!("tui-title-bar-connected-as").to_owned(),
                name: name.to_owned(),
            },
            None => Status::Loading(t!("tui-title-bar-loading").to_owned()),
        },
    }
}

#[cfg(test)]
mod tests;
