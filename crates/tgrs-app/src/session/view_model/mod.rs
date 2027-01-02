//! Plain-data view models built from a [`Session`](super::Session): every string, number
//! and flag a frontend draws, already worded and formatted. A frontend's view reads these
//! and its toolkit; nothing else.

pub mod amounts;
pub mod auth;
pub mod button;
pub mod chat;
pub mod chat_list;
pub mod composer;
pub mod drawer;
pub mod layout;
pub mod main_menu;
pub mod menu;
pub mod message;
pub mod profile;
pub mod question;

use tgrs_assets::Icon;

use crate::theme::chat::Initials;

/// How a chat or a message was read, for its check marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadMark {
    /// Not an outgoing message: no mark.
    None,
    /// Sent, not read yet (`✓`).
    Sent,
    /// Read (`✓✓`).
    Read,
}

impl ReadMark {
    /// The mark as text, with a trailing space when there is one.
    pub fn prefix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Sent => "✓ ",
            Self::Read => "✓✓ ",
        }
    }

    /// The mark as text, with a leading space when there is one.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Sent => " ✓",
            Self::Read => " ✓✓",
        }
    }

    /// The SVG icon for a graphical frontend; none when incoming.
    pub const fn icon(self) -> Option<Icon> {
        match self {
            Self::None => None,
            Self::Sent => Some(Icon::Check),
            Self::Read => Some(Icon::CheckDouble),
        }
    }
}

/// The bytes of a base64 string (TDLib's minithumbnails); `None` when it isn't base64.
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

/// The first `max` characters of `text`, with `…` when cut.
pub fn ellipsize(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        let cut: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    } else {
        text.to_owned()
    }
}

/// Up to two initials of a name, upper-cased (`"Ann Lee"` → `"AL"`).
pub fn initials(name: &str, which: Initials) -> String {
    let mut letters = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
    let first = letters.next();
    let other = match which {
        Initials::FirstTwo => letters.next(),
        Initials::FirstAndLast => letters.next_back(),
    };
    let letters = first.into_iter().chain(other);
    let mut out: String = letters.flat_map(char::to_uppercase).collect();
    if out.is_empty() {
        out.push('?');
    }
    out
}

/// What the color of the person or chat `id` is chosen by: the ID as Telegram has it, without
/// what TDLib puts before that of a supergroup or a channel.
pub fn color_seed(id: i64) -> i64 {
    /// What TDLib puts before it.
    const CHANNELS: i64 = 1_000_000_000_000;
    if id < -CHANNELS { id + CHANNELS } else { id }
}

#[cfg(test)]
mod tests;
