//! The icons: SVGs, and characters for a terminal.

use std::{collections::HashMap, sync::LazyLock};

/// The icons' characters for a terminal, by name.
static GLYPHS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/icons/glyphs.json"))
        .expect("assets/icons/glyphs.json is embedded and tested")
});

macro_rules! icons {
    ($($(#[$doc:meta])* $icon:ident = $name:literal,)*) => {
        /// An icon of `assets/icons`: an SVG drawn in `currentColor`, and a character for
        /// a terminal.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($(#[$doc])* $icon,)*
        }

        impl Icon {
            /// Every icon.
            pub const ALL: &[Self] = &[$(Self::$icon,)*];

            /// Its file name, without `.svg`.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$icon => $name,)*
                }
            }

            /// What an asset loader calls it: `icons/<name>.svg`.
            pub const fn path(self) -> &'static str {
                match self {
                    $(Self::$icon => concat!("icons/", $name, ".svg"),)*
                }
            }

            /// The SVG, whose `currentColor` is the color to draw it in.
            pub const fn svg(self) -> &'static str {
                match self {
                    $(Self::$icon => include_str!(
                        concat!("../../assets/icons/", $name, ".svg")
                    ),)*
                }
            }
        }
    };
}

icons! {
    /// Attach a file.
    Attach = "attach",
    /// A thinner [`Self::Attach`].
    AttachLight = "attach_light",
    /// Back to the chats.
    Back = "back",
    /// Notifications are on.
    Bell = "bell",
    /// Muted, or the next message is silent.
    BellOff = "bell_off",
    /// A bot.
    Bot = "bot",
    /// Done, or chosen.
    Check = "check",
    /// Read by the recipient.
    CheckDouble = "check_double",
    /// A read message, in thin lines.
    CheckDoubleLight = "check_double_light",
    /// A sent message, in thin lines.
    CheckLight = "check_light",
    /// An option that is off.
    CheckboxOff = "checkbox_off",
    /// An option that is on.
    CheckboxOn = "checkbox_on",
    /// A message that can be selected.
    Circle = "circle",
    /// Close or cancel.
    Close = "close",
    /// To the latest messages.
    Down = "down",
    /// Downloading.
    Download = "download",
    /// Edit.
    Edit = "edit",
    /// Emoji, stickers and GIFs.
    Emoji = "emoji",
    /// A larger, thinner [`Self::Emoji`].
    EmojiLight = "emoji_light",
    /// Opens something to choose from.
    Expand = "expand",
    /// Show a password.
    Eye = "eye",
    /// Hide a password.
    EyeOff = "eye_off",
    /// All chats.
    FolderAll = "folder_all",
    /// All chats, filled.
    FolderAllFilled = "folder_all_filled",
    /// Archived chats.
    FolderArchive = "folder_archive",
    /// Archived chats, filled.
    FolderArchiveFilled = "folder_archive_filled",
    /// Channels.
    FolderChannels = "folder_channels",
    /// Channels, filled.
    FolderChannelsFilled = "folder_channels_filled",
    /// Groups.
    FolderGroups = "folder_groups",
    /// Groups, filled.
    FolderGroupsFilled = "folder_groups_filled",
    /// People.
    FolderPersonal = "folder_personal",
    /// People, filled.
    FolderPersonalFilled = "folder_personal_filled",
    /// Chats with unread messages.
    FolderUnread = "folder_unread",
    /// Chats with unread messages, filled.
    FolderUnreadFilled = "folder_unread_filled",
    /// Forwarded, or a quoted reply.
    Forward = "forward",
    /// The panel about the chat.
    Info = "info",
    /// A link.
    Link = "link",
    /// Closed: nothing can be written.
    Lock = "lock",
    /// tgrs's own mark: a speech bubble with a "t".
    Mark = "mark",
    /// The highlighted row.
    Marker = "marker",
    /// The main menu.
    Menu = "menu",
    /// A thinner, wider [`Self::Menu`].
    MenuLight = "menu_light",
    /// More actions of a chat.
    More = "more",
    /// More actions of a message.
    MoreHorizontal = "more_horizontal",
    /// A larger [`Self::More`].
    MoreLarge = "more_large",
    /// Online.
    Online = "online",
    /// Attach what is on the clipboard.
    Paste = "paste",
    /// Paused.
    Pause = "pause",
    /// Pinned.
    Pin = "pin",
    /// Pinned, filled.
    PinFilled = "pin_filled",
    /// Back to where a jump started.
    Return = "return",
    /// Search.
    Search = "search",
    /// A [`Self::Search`] with a longer handle.
    SearchLight = "search_light",
    /// Send.
    Send = "send",
    /// Custom-emoji reaction mark.
    Star = "star",
    /// Topics of a forum.
    Topics = "topics",
}

impl Icon {
    /// The icon at `path` ([`Self::path`]).
    pub fn at(path: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|icon| icon.path() == path)
    }

    /// The character a terminal shows for it.
    pub fn glyph(self) -> &'static str {
        GLYPHS.get(self.name()).copied().unwrap_or("?")
    }
}

#[cfg(test)]
mod tests;
