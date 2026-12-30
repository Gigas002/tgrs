//! Backend-neutral Telegram bot keyboards (inline & reply markups) and callback answers (`#52`).

/// Metadata for a bot slash command (`/start`, `/help`, etc.).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BotCommandInfo {
    /// Command name without leading `/`.
    pub command: String,
    /// Human-readable description.
    pub description: String,
}

/// Action triggered when pressing an inline keyboard button on a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineButtonAction {
    /// Send a callback query (`messages.getBotCallbackAnswer`) with opaque payload bytes.
    Callback(Vec<u8>),
    /// Open an external `http(s)://` or `tg://` URL.
    Url(String),
    /// Copy text to the system clipboard.
    CopyText(String),
    /// Prefill an inline bot query in the composer (`@bot query`).
    SwitchInline {
        /// Initial query text.
        query: String,
        /// Whether to switch inline within the current chat.
        same_peer: bool,
    },
}

/// One button inside a message's inline keyboard grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineButton {
    /// Visible button label.
    pub text: String,
    /// Action triggered on press.
    pub action: InlineButtonAction,
}

/// Keyboard or reply markup attached to a bot message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplyMarkup {
    /// Interactive grid of inline buttons rendered beneath the message bubble.
    InlineKeyboard(Vec<Vec<InlineButton>>),
    /// Custom reply keyboard shown above the composer; clicking a button sends its label.
    ReplyKeyboard {
        /// Rows of button labels.
        rows: Vec<Vec<String>>,
        /// Hide the keyboard after a single press.
        one_time: bool,
        /// Optional placeholder hint.
        placeholder: String,
    },
    /// Instructs the client to hide any active reply keyboard.
    RemoveKeyboard,
}

/// Response from Telegram to a bot callback query (`messages.getBotCallbackAnswer`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallbackAnswer {
    /// Toast or alert message text from the bot, if any.
    pub message: Option<String>,
    /// True when Telegram asks for an alert modal rather than a transient toast.
    pub alert: bool,
    /// Optional URL to open.
    pub url: Option<String>,
}

#[cfg(test)]
mod tests;
