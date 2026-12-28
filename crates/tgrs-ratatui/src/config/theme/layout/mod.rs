//! `[ui.panes]`, `[ui.title_bar]` and `[ui.status_bar]`: what only a terminal's layout has. Where the panes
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

/// The names of the items and buttons on a bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    /// `left`.
    pub left: Vec<String>,
    /// `right`.
    pub right: Vec<String>,
}

impl Listed {
    /// Those of the title bar, unless the theme lists others.
    fn title() -> Self {
        Self {
            left: vec!["program".into(), "account".into()],
            right: Vec::new(),
        }
    }

    /// Those of the status bar, unless the theme lists others.
    pub(super) fn status() -> Self {
        Self {
            left: vec!["hints".into()],
            right: Vec::new(),
        }
    }

    /// Reads the field `name` of `[ui.<bar>]`.
    fn read_field(&mut self, reader: &mut Reader, bar: &str, name: &str, value: &toml::Value) {
        let entry = format!("[ui.{bar}] {name}");
        let list = match name {
            "left" => &mut self.left,
            "right" => &mut self.right,
            _ => return reader.skip(&entry, "is unknown"),
        };
        if let Some(names) = reader.texts(&entry, value) {
            *list = names;
        }
    }

    /// Reads `[ui.status_bar]`.
    pub(super) fn read_status(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            self.read_field(reader, "status_bar", name, value);
        }
    }
}

/// `[ui.title_bar]`: the line with the program and who is signed in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TitleBar {
    /// It is shown.
    pub visible: bool,
    /// The top or the bottom.
    pub side: Side,
    /// What is on it.
    pub listed: Listed,
}

impl Default for TitleBar {
    fn default() -> Self {
        Self {
            visible: true,
            side: Side::Top,
            listed: Listed::title(),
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
                _ => self.listed.read_field(reader, "title_bar", name, value),
            }
        }
    }
}
