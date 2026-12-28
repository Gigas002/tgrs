//! `[ui.panes]` and `[ui.title_bar]`: what only a terminal's layout has. Where the panes
//! are, and whether they are shown, is in `[panels]`, which every frontend reads.

use tgrs_app::theme::{panels::Side, reader::Reader};

use crate::ui::{MAX_CHAT_LIST_SIZE, MAX_PROMPT_SIZE, MIN_CHAT_LIST_SIZE, MIN_PROMPT_SIZE};

#[cfg(test)]
mod tests;

/// A pane beside the chat.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pane {
    /// `chats`: the chat list.
    Chats,
    /// `archive`: the archived chats.
    Archive,
    /// `topics`: a forum's topics.
    Topics,
}

const PANES: [(&str, Pane); 3] = [
    ("chats", Pane::Chats),
    ("archive", Pane::Archive),
    ("topics", Pane::Topics),
];

/// `[ui.panes]`: how big the panes are at first, and their order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Panes {
    /// The chat list's width, in percent of the terminal's.
    pub chats: u16,
    /// The archive's width, in percent.
    pub archive: u16,
    /// The topic list's width, in percent.
    pub topics: u16,
    /// The composer's rows, borders included.
    pub composer: u16,
    /// Which pane beside the chat is where, from the terminal's edge.
    pub order: [Pane; 3],
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            chats: 20,
            archive: 20,
            topics: 20,
            composer: MIN_PROMPT_SIZE,
            order: PANES.map(|(_, pane)| pane),
        }
    }
}

impl Panes {
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[ui.panes] {name}");
            let mut size = |size: &mut u16, min: u16, max: u16| {
                if let Some(read) = reader.number(&entry, value, min.into(), max.into()) {
                    *size = read.round() as u16;
                }
            };
            let (min, max) = (MIN_CHAT_LIST_SIZE, MAX_CHAT_LIST_SIZE);
            match name.as_str() {
                "chats" => size(&mut self.chats, min, max),
                "archive" => size(&mut self.archive, min, max),
                "topics" => size(&mut self.topics, min, max),
                "composer" => size(&mut self.composer, MIN_PROMPT_SIZE, MAX_PROMPT_SIZE),
                "order" => {
                    for listed in reader.texts(&entry, value).unwrap_or_default().iter().rev() {
                        match PANES.iter().find(|(name, _)| name == listed) {
                            // Those that aren't listed stay behind
                            Some((_, pane)) => self.order.sort_by_key(|other| other != pane),
                            None => reader.skip(&format!("{entry}: {listed:?}"), "is unknown"),
                        }
                    }
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}

/// `[ui.title_bar]`: the line with the program and who is signed in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TitleBar {
    /// It is shown.
    pub visible: bool,
    /// The top or the bottom.
    pub side: Side,
}

impl Default for TitleBar {
    fn default() -> Self {
        Self {
            visible: true,
            side: Side::Top,
        }
    }
}

impl TitleBar {
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        const SIDES: [(&str, Side); 2] = [("top", Side::Top), ("bottom", Side::Bottom)];
        for (name, value) in fields {
            let entry = format!("[ui.title_bar] {name}");
            match name.as_str() {
                "visible" => self.visible = reader.flag(&entry, value).unwrap_or(self.visible),
                "side" => self.side = reader.choice(&entry, value, &SIDES).unwrap_or(self.side),
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
