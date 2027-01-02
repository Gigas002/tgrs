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
    /// What there is to know about a chat.
    About = "about",
    /// Add someone to the contacts.
    AddContact = "add_contact",
    /// More settings.
    Advanced = "advanced",
    /// Put a chat into the archive.
    Archive = "archive",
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
    /// A birthday, and the rest of a profile.
    Birthday = "birthday",
    /// Block someone.
    Block = "block",
    /// A bot.
    Bot = "bot",
    /// In the corner of a button that copies something.
    ButtonCopy = "button_copy",
    /// In that of one that opens a link.
    ButtonLink = "button_link",
    /// In that of one that asks a bot in the text to send.
    ButtonQuery = "button_query",
    /// What will be sent later.
    Calendar = "calendar",
    /// To the messages.
    Chat = "chat",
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
    /// Clear a chat.
    Clear = "clear",
    /// Close or cancel.
    Close = "close",
    /// Code.
    Code = "code",
    /// The contacts.
    Contacts = "contacts",
    /// Copy.
    Copy = "copy",
    /// Delete.
    Delete = "delete",
    /// The devices tgrs and others are signed in on.
    Devices = "devices",
    /// To the latest messages.
    Down = "down",
    /// The same in thin lines.
    DownLight = "down_light",
    /// Downloading.
    Download = "download",
    /// A [`Self::Download`] that is only an arrow, for a circle.
    DownloadArrow = "download_arrow",
    /// Edit.
    Edit = "edit",
    /// A filled pencil.
    EditFilled = "edit_filled",
    /// Emoji, stickers and GIFs.
    Emoji = "emoji",
    /// A larger, thinner [`Self::Emoji`].
    EmojiLight = "emoji_light",
    /// Opens something to choose from.
    Expand = "expand",
    /// To show more, in thin lines.
    ExpandLight = "expand_light",
    /// Show a password.
    Eye = "eye",
    /// Hide a password.
    EyeOff = "eye_off",
    /// A file.
    File = "file",
    /// A [`Self::File`] without a line around it.
    FileFilled = "file_filled",
    /// A folder of files.
    Folder = "folder",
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
    /// A filled [`Self::Forward`].
    ForwardFilled = "forward_filled",
    /// A GIF.
    Gif = "gif",
    /// The web.
    Globe = "globe",
    /// To the next unread reaction, in thin lines.
    HeartLight = "heart_light",
    /// The panel about the chat.
    Info = "info",
    /// To a message further up.
    Jump = "jump",
    /// The keyboard.
    Keyboard = "keyboard",
    /// Leave, or sign out.
    Leave = "leave",
    /// A link.
    Link = "link",
    /// Closed: nothing can be written.
    Lock = "lock",
    /// tgrs's own mark: a speech bubble with a "t".
    Mark = "mark",
    /// The highlighted row.
    Marker = "marker",
    /// The members of a group.
    Members = "members",
    /// To the next unread mention, in thin lines.
    MentionLight = "mention_light",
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
    /// Further down.
    MoveDown = "move_down",
    /// Further up.
    MoveUp = "move_up",
    /// Music.
    Music = "music",
    /// No sound for a while.
    MuteFor = "mute_for",
    /// Dark colors.
    Night = "night",
    /// Online.
    Online = "online",
    /// Colors.
    Palette = "palette",
    /// Attach what is on the clipboard.
    Paste = "paste",
    /// Paused.
    Pause = "pause",
    /// A photo.
    Photo = "photo",
    /// A selected message.
    Picked = "picked",
    /// Pinned.
    Pin = "pin",
    /// Pinned, filled.
    PinFilled = "pin_filled",
    /// The pinned messages.
    PinnedList = "pinned_list",
    /// Play.
    Play = "play",
    /// A profile.
    Profile = "profile",
    /// A QR code.
    QrCode = "qr_code",
    /// Questions and answers.
    Question = "question",
    /// Quote a part of a message.
    Quote = "quote",
    /// Mark as read.
    Read = "read",
    /// Put something else in its place.
    Replace = "replace",
    /// Reply.
    Reply = "reply",
    /// A filled arrow back.
    ReplyFilled = "reply_filled",
    /// Report to Telegram.
    Report = "report",
    /// Back to where a jump started.
    Return = "return",
    /// Saved messages.
    Saved = "saved",
    /// Send later.
    Schedule = "schedule",
    /// Search.
    Search = "search",
    /// A [`Self::Search`] with a longer handle.
    SearchLight = "search_light",
    /// Select.
    Select = "select",
    /// Send.
    Send = "send",
    /// Settings.
    Settings = "settings",
    /// Custom-emoji reaction mark.
    Star = "star",
    /// Drafts put aside.
    Stash = "stash",
    /// What is kept on this computer.
    Storage = "storage",
    /// Opens another menu beside this one.
    Submenu = "submenu",
    /// Messages that go away.
    Timer = "timer",
    /// Topics of a forum.
    Topics = "topics",
    /// No longer pinned.
    Unpin = "unpin",
    /// Mark as unread.
    Unread = "unread",
    /// A username.
    Username = "username",
    /// A video.
    Video = "video",
    /// A voice message.
    Voice = "voice",
    /// Closes the window.
    WindowClose = "window_close",
    /// Lets the window fill the screen.
    WindowMaximize = "window_maximize",
    /// Puts the window away.
    WindowMinimize = "window_minimize",
    /// Gives the window back the size it had.
    WindowRestore = "window_restore",
}

impl Icon {
    /// The character a terminal shows for it.
    pub fn glyph(self) -> &'static str {
        GLYPHS.get(self.name()).copied().unwrap_or("?")
    }
}

#[cfg(test)]
mod tests;
