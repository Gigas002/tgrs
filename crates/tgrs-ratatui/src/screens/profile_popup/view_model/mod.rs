//! What the profile popup shows, from the profile: the title, the fields, and whether it
//! is still loading.

use tgrs_core::model::{ChatKind, Profile};

use super::ProfilePopup;
use crate::widgets::message;

/// Widest the name gets in the popup title.
const TITLE_NAME_WIDTH: usize = 40;

/// The profile popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileVm {
    /// The frame's title.
    pub title: String,
    /// Each field's label and value.
    pub fields: Vec<(String, String)>,
    /// What to say while the profile is loading.
    pub loading: Option<String>,
}

/// What `popup` shows: None while it has no profile.
pub fn build(popup: &ProfilePopup) -> Option<ProfileVm> {
    popup.profile.as_ref().map(props)
}

/// What `profile` shows.
pub fn props(profile: &Profile) -> ProfileVm {
    ProfileVm {
        title: title(profile),
        fields: profile
            .fields()
            .into_iter()
            .map(|(label, value)| (label.to_owned(), value))
            .collect(),
        loading: (!profile.is_loaded).then(|| "Loading…".to_owned()),
    }
}

/// The title of the popup: the chat's icon and name.
pub fn title(profile: &Profile) -> String {
    let icon = if profile.is_me {
        ChatKind::Private.icon()
    } else {
        profile.kind.icon()
    };
    let name = if profile.name.is_empty() {
        "Profile".to_owned()
    } else {
        message::truncate_display_width(&profile.name, TITLE_NAME_WIDTH)
    };
    if profile.is_me {
        format!("{icon} {name} (you)")
    } else {
        format!("{icon} {name}")
    }
}

#[cfg(test)]
mod tests;
