//! `[menus]`: what is in the menus.

use items::{ChatItem, List, MessageItem, Named as _};

use super::reader::Reader;

pub mod items;
#[cfg(test)]
mod tests;

/// `[menus]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menus {
    /// The main menu.
    pub main: Main,
    /// How a chat's sound is turned off in its menu.
    pub mute: Mute,
    /// Where the reactions to choose from are in the menu of a message.
    pub reactions: Reactions,
    /// How what can't be undone is asked about, in Settings too.
    pub confirm: Confirm,
    /// What the entries say.
    pub words: Words,
    /// Only entries that fit the message are in its menu: none that can't work with it, or has
    /// no point there.
    pub fitting: bool,
    /// Which messages an entry of an album's menu is about.
    pub albums: Albums,
    /// The entries for a message.
    pub message: List<MessageItem>,
    /// The entries for a chat of the chat list.
    pub chat: List<ChatItem>,
    /// The entries for the open chat, from the button over its messages.
    pub open_chat: List<ChatItem>,
}

impl Default for Menus {
    fn default() -> Self {
        let chat: List<_> = ChatItem::ALL.iter().copied().map(Some).collect();
        let message = MessageItem::ALL.iter().copied();
        Self {
            main: Main::default(),
            mute: Mute::default(),
            reactions: Reactions::default(),
            confirm: Confirm::default(),
            words: Words::default(),
            fitting: false,
            albums: Albums::default(),
            // Others do the same
            message: message
                .filter(|item| !matches!(item, MessageItem::CopyPhone | MessageItem::Delete))
                .map(Some)
                .collect(),
            open_chat: chat.clone(),
            chat,
        }
    }
}

/// The main menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Main {
    /// As Settings are.
    #[default]
    Page,
    /// It comes from the left edge of the window, over what is there, as in Telegram Desktop.
    Drawer,
}

const MAINS: [(&str, Main); 2] = [("page", Main::Page), ("drawer", Main::Drawer)];

/// How a chat's sound is turned off in its menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mute {
    /// One entry until it is turned on again, and another for a while.
    #[default]
    Apart,
    /// One entry that opens a menu with both.
    Together,
}

const MUTES: [(&str, Mute); 2] = [("apart", Mute::Apart), ("together", Mute::Together)];

/// Where the reactions to choose from are in the menu of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reactions {
    /// Over its entries.
    #[default]
    Inside,
    /// On their own over the menu, with an arrow for more of them.
    Strip,
}

const REACTIONS: [(&str, Reactions); 2] =
    [("inside", Reactions::Inside), ("strip", Reactions::Strip)];

/// How what can't be undone is asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Confirm {
    /// It is to be pressed again.
    #[default]
    Again,
    /// In a box over the window.
    Box,
}

const CONFIRMS: [(&str, Confirm); 2] = [("again", Confirm::Again), ("box", Confirm::Box)];

/// What the entries of the menus say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Words {
    /// tgrs's own words.
    #[default]
    Own,
    /// Those of Telegram Desktop.
    Telegram,
}

const WORDS: [(&str, Words); 2] = [("own", Words::Own), ("telegram", Words::Telegram)];

/// Which messages of an album an entry of its menu is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Albums {
    /// The one under the pointer.
    #[default]
    Part,
    /// To forward, delete or report: all of them.
    Whole,
}

const ALBUMS: [(&str, Albums); 2] = [("part", Albums::Part), ("whole", Albums::Whole)];

impl Menus {
    /// Lays `[menus]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[menus] {name}");
            match name.as_str() {
                "main" => self.main = reader.choice(&entry, value, &MAINS).unwrap_or(self.main),
                "mute" => self.mute = reader.choice(&entry, value, &MUTES).unwrap_or(self.mute),
                "reactions" => {
                    let reactions = reader.choice(&entry, value, &REACTIONS);
                    self.reactions = reactions.unwrap_or(self.reactions);
                }
                "confirm" => {
                    let confirm = reader.choice(&entry, value, &CONFIRMS);
                    self.confirm = confirm.unwrap_or(self.confirm);
                }
                "words" => {
                    self.words = reader.choice(&entry, value, &WORDS).unwrap_or(self.words);
                }
                "fitting" => self.fitting = reader.flag(&entry, value).unwrap_or(self.fitting),
                "albums" => {
                    self.albums = reader.choice(&entry, value, &ALBUMS).unwrap_or(self.albums);
                }
                "message" => {
                    if let Some(list) = items::read(reader, &entry, value) {
                        self.message = list;
                    }
                }
                "chat" => {
                    if let Some(list) = items::read(reader, &entry, value) {
                        self.chat = list;
                    }
                }
                "open_chat" => {
                    if let Some(list) = items::read(reader, &entry, value) {
                        self.open_chat = list;
                    }
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
