//! What the reply line says, from the text of the message replied to.

use tgrs_core::t;

/// The reply line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyMessageVm {
    /// The frame's title.
    pub title: String,
    /// The message's text.
    pub text: String,
}

/// The reply line for a message saying `text`.
pub fn build(text: &str) -> ReplyMessageVm {
    ReplyMessageVm {
        title: t!("tui-replying-to").to_owned(),
        text: text.to_owned(),
    }
}

#[cfg(test)]
mod tests;
