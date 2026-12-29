//! The message composer: its text, what it replies to or edits, silent sending, the
//! `@bot query` inline lookup and the Emoji / Stickers / GIFs picker.

use tgrs_core::model::{
    InlineQueryResponse, LinkPreviewOptions, StickerSetEntry, TextQuote, parse_inline_bot_query,
};
use tgrs_i18n::t;

pub mod autocomplete;

/// A running `@bot query` lookup above the composer.
#[derive(Debug, Clone, PartialEq)]
pub struct InlineQueryState {
    /// The bot's username, without `@`.
    pub bot_username: String,
    /// The text after `@bot `.
    pub query: String,
    /// A request is in flight.
    pub loading: bool,
    /// The latest answer (kept while a new query for the same bot loads).
    pub response: Option<InlineQueryResponse>,
    /// The last error.
    pub error: Option<String>,
}

/// The picker's tab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PickerTab {
    /// Emoji to insert.
    Emoji,
    /// The installed sticker sets.
    #[default]
    Stickers,
    /// `@gif` search shortcuts.
    Gifs,
}

/// The Emoji / Stickers / GIFs picker.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PickerState {
    /// It is shown.
    pub open: bool,
    /// The tab shown.
    pub tab: PickerTab,
    /// The installed sticker sets.
    pub sets: Vec<StickerSetEntry>,
    /// The set whose stickers are shown.
    pub active_set: Option<StickerSetEntry>,
    /// The sets were loaded, if only to find there are none.
    pub loaded: bool,
}

impl PickerState {
    /// The set whose stickers are shown: the picked one, or the first.
    pub fn shown_set(&self) -> Option<&StickerSetEntry> {
        let active = self.active_set.as_ref().map(|set| set.id);
        self.sets
            .iter()
            .find(|set| Some(set.id) == active)
            .or_else(|| self.sets.first())
    }

    /// Why no sticker is shown.
    pub fn empty_notice(&self) -> &'static str {
        match self.shown_set() {
            None if self.loaded => t!("composer-no-sticker-sets-installed"),
            None => t!("composer-loading-sticker-sets"),
            Some(set) if set.is_loaded() => t!("composer-this-set-has-no-stickers"),
            Some(_) => t!("composer-loading-stickers"),
        }
    }

    /// Takes the installed sets, keeping the stickers already loaded; not the recent ones,
    /// which change with each sticker sent.
    pub fn merge_sets(&mut self, mut sets: Vec<StickerSetEntry>) {
        for set in &mut sets {
            let loaded = self
                .sets
                .iter()
                .find(|old| old.id == set.id && old.id != StickerSetEntry::RECENT);
            if let Some(old) = loaded.filter(|old| old.is_loaded() && !set.is_loaded()) {
                set.stickers.clone_from(&old.stickers);
                set.size = old.size;
            }
        }
        self.sets = sets;
        self.loaded = true;
    }
}

/// The composer's state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComposerState {
    /// The text being written.
    pub text: String,
    /// The message replied to: id and a short quote.
    pub reply_to: Option<(i64, String)>,
    /// Wire-protocol quoted excerpt when replying to a selected snippet.
    pub reply_quote: Option<TextQuote>,
    /// The message being edited.
    pub editing: Option<i64>,
    /// Send the next message without a notification.
    pub silent: bool,
    /// Link preview controls when a URL is present in the draft.
    pub link_preview: LinkPreviewOptions,
    /// First `http(s)://` URL detected inside [`Self::text`], if any.
    pub detected_url: Option<String>,
    /// Selected row index inside the composer autocomplete popup.
    pub autocomplete_selected: usize,
    /// True after the user pressed `Esc` to dismiss autocomplete for the current text.
    pub autocomplete_dismissed: bool,
    /// The `@bot query` lookup.
    pub inline_query: Option<InlineQueryState>,
    /// The Emoji / Stickers / GIFs picker.
    pub picker: PickerState,
    /// The draft last loaded or saved: the text was edited here when it differs.
    pub saved_draft: String,
}

/// The inline-bot request to send after the text changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineRequest {
    /// The bot's username.
    pub bot_username: String,
    /// The query.
    pub query: String,
}

impl ComposerState {
    /// Sets the text and starts, keeps or ends the `@bot query` lookup. Returns the request
    /// to send when the bot or the query changed. `in_chat` is false when no chat is open.
    pub fn set_text(&mut self, text: String, in_chat: bool) -> Option<InlineRequest> {
        if text != self.text {
            self.autocomplete_dismissed = false;
            self.autocomplete_selected = 0;
        }
        self.text = text;
        self.detected_url = autocomplete::detect_url(&self.text);
        if self.detected_url.is_none() {
            self.link_preview = LinkPreviewOptions::default();
        }
        let parsed = in_chat
            .then(|| parse_inline_bot_query(&self.text))
            .flatten();
        let Some((bot, query)) = parsed else {
            self.inline_query = None;
            return None;
        };
        let unchanged = self
            .inline_query
            .as_ref()
            .is_some_and(|iq| iq.bot_username.eq_ignore_ascii_case(bot) && iq.query == query);
        if unchanged {
            return None;
        }
        let previous = self
            .inline_query
            .take()
            .filter(|iq| iq.bot_username.eq_ignore_ascii_case(bot))
            .and_then(|iq| iq.response);
        let request = InlineRequest {
            bot_username: bot.to_owned(),
            query: query.to_owned(),
        };
        self.inline_query = Some(InlineQueryState {
            bot_username: request.bot_username.clone(),
            query: request.query.clone(),
            loading: true,
            response: previous,
            error: None,
        });
        Some(request)
    }

    /// Takes an inline-bot answer if it is for the current query.
    pub fn inline_loaded(&mut self, response: InlineQueryResponse) {
        if let Some(iq) = self.inline_query.as_mut()
            && iq.bot_username.eq_ignore_ascii_case(&response.bot_username)
            && iq.query == response.query
        {
            iq.loading = false;
            iq.error = None;
            iq.response = Some(response);
        }
    }

    /// Takes an inline-bot error if it is for the current query.
    pub fn inline_failed(&mut self, bot_username: &str, query: &str, message: String) {
        if let Some(iq) = self.inline_query.as_mut()
            && iq.bot_username.eq_ignore_ascii_case(bot_username)
            && iq.query == query
        {
            iq.loading = false;
            iq.error = Some(message);
        }
    }

    /// Takes what to send: the trimmed text, the reply and the edited message; clears them.
    /// `None` (and nothing cleared) when the text is blank, unless `blank` is allowed: it
    /// removes the caption of an edited message.
    pub fn take_message(&mut self, blank: bool) -> Option<(String, Option<i64>, Option<i64>)> {
        let text = self.text.trim().to_owned();
        if text.is_empty() && !(blank && self.editing.is_some()) {
            return None;
        }
        self.text.clear();
        self.saved_draft.clear();
        self.inline_query = None;
        self.detected_url = None;
        self.autocomplete_dismissed = false;
        self.autocomplete_selected = 0;
        let reply = self.reply_to.take().map(|(id, _)| id);
        if reply.is_none() {
            self.reply_quote = None;
        }
        Some((text, reply, self.editing.take()))
    }

    /// Forgets the reply, the edit, the lookup and closes the picker (a chat switch).
    pub fn reset_for_chat(&mut self, draft: String) {
        self.saved_draft.clone_from(&draft);
        self.text = draft;
        self.reply_to = None;
        self.reply_quote = None;
        self.editing = None;
        self.inline_query = None;
        self.link_preview = LinkPreviewOptions::default();
        self.detected_url = autocomplete::detect_url(&self.text);
        self.autocomplete_dismissed = false;
        self.autocomplete_selected = 0;
        self.picker.open = false;
    }
}

#[cfg(test)]
mod tests;
