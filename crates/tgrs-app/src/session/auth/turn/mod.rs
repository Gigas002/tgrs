//! Which way the pages of signing in turn.

use super::AuthStep;

#[cfg(test)]
mod tests;

/// How a page of signing in takes the place of the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// To a later page.
    Ahead,
    /// To an earlier one.
    Back,
    /// From the start page, which has a cover.
    Uncover,
    /// To the start page, which has a cover.
    Cover,
}

impl Turn {
    /// How the page of `after` comes after that of `before`, if they are two of them: the user
    /// `goes_back`, and the start page `has_cover`.
    pub fn between(
        before: AuthStep,
        after: AuthStep,
        goes_back: bool,
        has_cover: bool,
    ) -> Option<Self> {
        // Neither the program's start nor its chats are pages of it
        let pages = before != AuthStep::Connecting && after != AuthStep::Ready;
        (pages && before != after).then_some(match (before, after) {
            (AuthStep::Welcome, _) if has_cover => Self::Uncover,
            (_, AuthStep::Welcome) if has_cover => Self::Cover,
            _ if goes_back => Self::Back,
            _ => Self::Ahead,
        })
    }
}
