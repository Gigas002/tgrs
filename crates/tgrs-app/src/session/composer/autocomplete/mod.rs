//! Headless composer autocomplete engine for `@mentions`, `#hashtags`, `/commands`, and
//! `:emoji:` shortcodes, plus lightweight URL detection for link-preview controls.

use std::collections::BTreeSet;

use tgrs_core::model::{MessageEntry, UserRecord};

/// Maximum number of suggestions shown in the composer autocomplete popover.
pub const MAX_SUGGESTIONS: usize = 8;

/// Which trigger prefix activated autocomplete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerKind {
    /// `@username` mention.
    Mention,
    /// `#hashtag` from recent messages.
    Hashtag,
    /// `/command` bot command.
    Command,
    /// `:shortcode:` emoji completion.
    Emoji,
}

/// A single autocomplete suggestion item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// Primary text shown in the popover (e.g. `@alice`, `#rust`, `🔥 :fire:`).
    pub label: String,
    /// Secondary detail (e.g. full name, shortcode).
    pub detail: String,
    /// Exact text inserted in place of the trigger token (without trailing space).
    pub insert: String,
}

/// Active trigger span at the end of the composer input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveTrigger {
    /// Trigger kind (`@`, `#`, `/`, or `:`).
    pub kind: TriggerKind,
    /// Byte offset where the trigger character starts inside the composer text.
    pub start: usize,
    /// Query text typed after the trigger character.
    pub query: String,
}

/// Built-in `:shortcode:` emoji dictionary (100+ common Telegram Desktop shortcodes).
pub const EMOJI_SHORTCODES: &[(&str, &str)] = &[
    ("smile", "😄"),
    ("grin", "😁"),
    ("joy", "😂"),
    ("rofl", "🤣"),
    ("wink", "😉"),
    ("blush", "😊"),
    ("innocent", "😇"),
    ("heart_eyes", "😍"),
    ("kissing_heart", "😘"),
    ("yum", "😋"),
    ("sunglasses", "😎"),
    ("thinking", "🤔"),
    ("neutral", "😐"),
    ("expressionless", "😑"),
    ("unamused", "😒"),
    ("rolling_eyes", "🙄"),
    ("sweat_smile", "😅"),
    ("sweat", "😓"),
    ("pensive", "😔"),
    ("confused", "😕"),
    ("disappointed", "😞"),
    ("cry", "😢"),
    ("sob", "😭"),
    ("scream", "😱"),
    ("angry", "😠"),
    ("rage", "😡"),
    ("triumph", "😤"),
    ("sleepy", "😪"),
    ("sleeping", "😴"),
    ("mask", "😷"),
    ("mind_blown", "🤯"),
    ("partying", "🥳"),
    ("pleading", "🥺"),
    ("skull", "💀"),
    ("clown", "🤡"),
    ("ghost", "👻"),
    ("alien", "👽"),
    ("robot", "🤖"),
    ("wave", "👋"),
    ("ok_hand", "👌"),
    ("v", "✌️"),
    ("crossed_fingers", "🤞"),
    ("thumbsup", "👍"),
    ("+1", "👍"),
    ("thumbsdown", "👎"),
    ("-1", "👎"),
    ("clap", "👏"),
    ("raised_hands", "🙌"),
    ("handshake", "🤝"),
    ("pray", "🙏"),
    ("muscle", "💪"),
    ("eyes", "👀"),
    ("brain", "🧠"),
    ("heart", "❤️"),
    ("broken_heart", "💔"),
    ("orange_heart", "🧡"),
    ("yellow_heart", "💛"),
    ("green_heart", "💚"),
    ("blue_heart", "💙"),
    ("purple_heart", "💜"),
    ("fire", "🔥"),
    ("sparkles", "✨"),
    ("star", "⭐"),
    ("zap", "⚡"),
    ("boom", "💥"),
    ("100", "💯"),
    ("tada", "🎉"),
    ("confetti", "🎊"),
    ("trophy", "🏆"),
    ("medal", "🏅"),
    ("crown", "👑"),
    ("gem", "💎"),
    ("rocket", "🚀"),
    ("airplane", "✈️"),
    ("car", "🚗"),
    ("house", "🏠"),
    ("coffee", "☕"),
    ("tea", "🍵"),
    ("beer", "🍺"),
    ("pizza", "🍕"),
    ("burger", "🍔"),
    ("cake", "🎂"),
    ("apple", "🍎"),
    ("crab", "🦀"),
    ("penguin", "🐧"),
    ("cat", "🐱"),
    ("dog", "🐶"),
    ("fox", "🦊"),
    ("owl", "🦉"),
    ("bug", "🐛"),
    ("sun", "☀️"),
    ("moon", "🌙"),
    ("cloud", "☁️"),
    ("rain", "🌧️"),
    ("rainbow", "🌈"),
    ("snowflake", "❄️"),
    ("computer", "💻"),
    ("keyboard", "⌨️"),
    ("phone", "📱"),
    ("camera", "📷"),
    ("bulb", "💡"),
    ("wrench", "🔧"),
    ("hammer", "🔨"),
    ("gear", "⚙️"),
    ("lock", "🔒"),
    ("key", "🔑"),
    ("pin", "📌"),
    ("paperclip", "📎"),
    ("link", "🔗"),
    ("book", "📖"),
    ("memo", "📝"),
    ("calendar", "📅"),
    ("clock", "🕒"),
    ("bell", "🔔"),
    ("search", "🔍"),
    ("check", "✅"),
    ("x", "❌"),
    ("warning", "⚠️"),
    ("question", "❓"),
    ("exclamation", "❗"),
    ("info", "ℹ️"),
    ("music", "🎵"),
    ("art", "🎨"),
    ("speech", "💬"),
];

/// Common Telegram bot commands offered when typing `/` at the start of a message.
const COMMON_COMMANDS: &[(&str, &str)] = &[
    ("/start", "Start or restart the bot"),
    ("/help", "Show bot help"),
    ("/settings", "Open bot settings"),
    ("/cancel", "Cancel current operation"),
];

/// Detects an active autocomplete trigger at the end of `text` (cursor assumed at end).
pub fn detect_trigger(text: &str) -> Option<ActiveTrigger> {
    if text.is_empty() || text.ends_with(char::is_whitespace) {
        return None;
    }
    let start = text.rfind(char::is_whitespace).map_or(0, |ws| {
        ws + text[ws..].chars().next().map_or(1, char::len_utf8)
    });
    let token = &text[start..];
    let mut chars = token.chars();
    let first = chars.next()?;
    let query = chars.as_str();
    let kind = match first {
        '@' => {
            // Avoid clashing with active `@bot query` (which has a space) or email addresses.
            if start > 0 && !text[..start].ends_with(char::is_whitespace) {
                return None;
            }
            TriggerKind::Mention
        }
        '#' => TriggerKind::Hashtag,
        '/' if start == 0 => TriggerKind::Command,
        ':' => {
            // Require at least 2 chars after `:` and no closing `:` yet.
            if query.len() < 2 || query.contains(':') {
                return None;
            }
            TriggerKind::Emoji
        }
        _ => return None,
    };
    Some(ActiveTrigger {
        kind,
        start,
        query: query.to_owned(),
    })
}

/// Computes up to [`MAX_SUGGESTIONS`] autocomplete suggestions for `text`.
pub fn suggestions(
    text: &str,
    users: &[&UserRecord],
    messages: &[MessageEntry],
) -> Option<(ActiveTrigger, Vec<Suggestion>)> {
    let trigger = detect_trigger(text)?;
    let needle = trigger.query.to_ascii_lowercase();
    let mut out = Vec::new();
    match trigger.kind {
        TriggerKind::Mention => {
            let mut candidates: Vec<&UserRecord> = users
                .iter()
                .copied()
                .filter(|u| {
                    let uname = u.active_usernames.first().map(String::as_str).unwrap_or("");
                    let name = u.full_name();
                    !uname.is_empty()
                        && (needle.is_empty()
                            || uname.to_ascii_lowercase().starts_with(&needle)
                            || name.to_ascii_lowercase().contains(&needle))
                })
                .collect();
            candidates.sort_by_key(|u| {
                let uname = u.active_usernames.first().map(String::as_str).unwrap_or("");
                (
                    !uname.to_ascii_lowercase().starts_with(&needle),
                    uname.to_ascii_lowercase(),
                )
            });
            for u in candidates.into_iter().take(MAX_SUGGESTIONS) {
                let uname = &u.active_usernames[0];
                out.push(Suggestion {
                    label: format!("@{uname}"),
                    detail: u.full_name(),
                    insert: format!("@{uname}"),
                });
            }
        }
        TriggerKind::Hashtag => {
            let mut seen = BTreeSet::new();
            for msg in messages.iter().rev() {
                for word in msg.message_content_to_string().split_whitespace() {
                    if let Some(tag) = word.strip_prefix('#') {
                        let clean: String = tag
                            .chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect();
                        if !clean.is_empty()
                            && (needle.is_empty()
                                || clean.to_ascii_lowercase().starts_with(&needle))
                        {
                            seen.insert(clean);
                        }
                    }
                }
            }
            for tag in seen.into_iter().take(MAX_SUGGESTIONS) {
                out.push(Suggestion {
                    label: format!("#{tag}"),
                    detail: String::new(),
                    insert: format!("#{tag}"),
                });
            }
        }
        TriggerKind::Command => {
            let mut seen = BTreeSet::new();
            for (cmd, desc) in COMMON_COMMANDS {
                let body = cmd.trim_start_matches('/');
                if needle.is_empty() || body.starts_with(&needle) {
                    seen.insert((*cmd).to_owned());
                    out.push(Suggestion {
                        label: (*cmd).to_owned(),
                        detail: (*desc).to_owned(),
                        insert: (*cmd).to_owned(),
                    });
                }
            }
            for msg in messages.iter().rev() {
                for word in msg.message_content_to_string().split_whitespace() {
                    if let Some(rest) = word.strip_prefix('/') {
                        let clean: String = rest
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                            .collect();
                        if !clean.is_empty() {
                            let full = format!("/{clean}");
                            if (needle.is_empty()
                                || clean.to_ascii_lowercase().starts_with(&needle))
                                && seen.insert(full.clone())
                                && out.len() < MAX_SUGGESTIONS
                            {
                                out.push(Suggestion {
                                    label: full.clone(),
                                    detail: String::new(),
                                    insert: full,
                                });
                            }
                        }
                    }
                }
            }
            out.truncate(MAX_SUGGESTIONS);
        }
        TriggerKind::Emoji => {
            let mut prefix_matches = Vec::new();
            let mut substr_matches = Vec::new();
            for &(code, emoji) in EMOJI_SHORTCODES {
                if code.starts_with(&needle) {
                    prefix_matches.push((code, emoji));
                } else if code.contains(&needle) {
                    substr_matches.push((code, emoji));
                }
            }
            for (code, emoji) in prefix_matches
                .into_iter()
                .chain(substr_matches)
                .take(MAX_SUGGESTIONS)
            {
                out.push(Suggestion {
                    label: format!("{emoji} :{code}:"),
                    detail: format!(":{code}:"),
                    insert: emoji.to_owned(),
                });
            }
        }
    }
    (!out.is_empty()).then_some((trigger, out))
}

/// Applies `suggestion` onto `text` at `trigger.start`, appending a trailing space.
pub fn apply_suggestion(text: &str, trigger: &ActiveTrigger, suggestion: &Suggestion) -> String {
    let idx = text.floor_char_boundary(trigger.start.min(text.len()));
    let prefix = &text[..idx];
    format!("{prefix}{} ", suggestion.insert)
}

/// Returns the first `http://` or `https://` URL found inside `text`, if any.
pub fn detect_url(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let trimmed = token.trim_matches(|c: char| "()[]<>,\"'".contains(c));
        if (trimmed.starts_with("https://") || trimmed.starts_with("http://")) && trimmed.len() > 10
        {
            return Some(trimmed.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests;
