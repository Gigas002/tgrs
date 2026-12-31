//! The entries of a menu, by the names a theme lists them with.

use crate::theme::reader::Reader;

/// The name of the line between two entries.
const LINE: &str = "line";

/// What can be in the list of a menu.
pub trait Named: Copy + 'static {
    /// All of them.
    const ALL: &'static [Self];

    /// Its name in `theme.toml`.
    fn name(self) -> &'static str;
}

/// A menu's entries in their order, with `None` for a line between two of them.
pub type List<T> = Vec<Option<T>>;

/// Reads the names in `value`; `None` if it is no list.
pub(super) fn read<T: Named>(
    reader: &mut Reader,
    entry: &str,
    value: &toml::Value,
) -> Option<List<T>> {
    let mut list = List::new();
    for name in reader.texts(entry, value)? {
        match T::ALL.iter().find(|item| item.name() == name) {
            Some(item) => list.push(Some(*item)),
            None if name == LINE => list.push(None),
            None => reader.skip(&format!("{entry}: {name:?}"), "is unknown"),
        }
    }
    Some(list)
}

macro_rules! items {
    ($(#[$of:meta])* $items:ident: $($(#[$doc:meta])* $item:ident = $name:literal,)*) => {
        $(#[$of])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $items {
            $($(#[$doc])* $item,)*
        }

        impl Named for $items {
            const ALL: &'static [Self] = &[$(Self::$item,)*];

            fn name(self) -> &'static str {
                match self { $(Self::$item => $name,)* }
            }
        }
    };
}

items! {
    /// An entry of a message's menu.
    MessageItem:
    /// Replies to it.
    Reply = "reply",
    /// Replies quoting what is selected of its text.
    Quote = "quote",
    /// Copies what is selected of its text.
    CopySelected = "copy_selected",
    /// Copies its text while nothing of it is selected.
    CopyText = "copy_text",
    /// Copies its blocks of code.
    CopyCode = "copy_code",
    /// Shows or hides its spoilers.
    Spoiler = "spoiler",
    /// Edits it.
    Edit = "edit",
    /// Gives it another file.
    ReplaceMedia = "replace_media",
    /// Forwards it.
    Forward = "forward",
    /// Goes to the message it replies to.
    GoToReply = "go_to_reply",
    /// Opens a link of its text.
    OpenLink = "open_link",
    /// Pins or unpins it.
    Pin = "pin",
    /// Selects it.
    Select = "select",
    /// Copies the link to it.
    CopyLink = "copy_link",
    /// Shows every reaction it can get, where no strip over the menu does.
    MoreReactions = "more_reactions",
    /// Opens its file.
    OpenMedia = "open_media",
    /// Saves its file.
    SaveMedia = "save_media",
    /// Copies its picture.
    CopyImage = "copy_image",
    /// Copies the name of its file.
    CopyFilename = "copy_filename",
    /// Shows its file in the file manager.
    ShowInFolder = "show_in_folder",
    /// Reports it.
    Report = "report",
    /// Tells who read it.
    SeenBy = "seen_by",
    /// Opens the chat with the contact it shares.
    ContactChat = "contact_chat",
    /// Adds the contact it shares.
    AddContact = "add_contact",
    /// Copies the phone number of the contact it shares.
    CopyPhone = "copy_phone",
    /// Deletes it, and asks for whom.
    Delete = "delete",
    /// Deletes it for you.
    DeleteForMe = "delete_for_me",
    /// Deletes it for everyone.
    DeleteForEveryone = "delete_for_everyone",
}

items! {
    /// An entry of a chat's menu.
    ChatItem:
    /// Opens its profile.
    Profile = "profile",
    /// Turns its sound off for a while, where one entry doesn't do both.
    MuteFor = "mute_for",
    /// Sets when its messages go away on their own.
    AutoDelete = "auto_delete",
    /// Turns its sound off or on.
    Mute = "mute",
    /// Archives it, or takes it from the archive.
    Archive = "archive",
    /// Pins or unpins it.
    Pin = "pin",
    /// Moves it among the pinned chats: two entries.
    MovePinned = "move_pinned",
    /// Marks it as read or unread.
    Read = "read",
    /// Blocks or unblocks who it is with.
    Block = "block",
    /// Reports it.
    Report = "report",
    /// Deletes its messages for you.
    ClearHistory = "clear_history",
    /// Deletes its messages for everyone.
    ClearHistoryForEveryone = "clear_history_for_everyone",
    /// Deletes or leaves it.
    Remove = "remove",
}
