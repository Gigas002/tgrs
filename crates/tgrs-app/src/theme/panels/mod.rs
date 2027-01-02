//! `[panels]`: where each panel is, how big, and the buttons on it.

use std::time::Duration;

use super::{
    buttons::{Button, Buttons},
    reader::Reader,
};

#[cfg(test)]
mod tests;

/// An edge of the window, or of the open chat for its own panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// At the left.
    Left,
    /// At the right.
    Right,
    /// At the top.
    Top,
    /// At the bottom.
    Bottom,
}

/// The sides of a panel as high as the window.
const BESIDE: &[(&str, Side)] = &[("left", Side::Left), ("right", Side::Right)];
/// The sides of a panel as wide as the chat.
const ACROSS: &[(&str, Side)] = &[("top", Side::Top), ("bottom", Side::Bottom)];
/// Any edge of the window (used by [`Panel::Chats`], which can be vertical or horizontal).
const ANY_SIDE: &[(&str, Side)] = &[
    ("left", Side::Left),
    ("right", Side::Right),
    ("top", Side::Top),
    ("bottom", Side::Bottom),
];
/// Minimum, default, and maximum height of a horizontal [`Panel::Chats`] strip.
const CHATS_ACROSS_SIZES: [f32; 3] = [48.0, 76.0, 400.0];

macro_rules! panels {
    ($($(#[$doc:meta])* $panel:ident = $name:literal, $side:ident, $sizes:expr;)*) => {
        /// A part of the window with a place of its own.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Panel {
            $($(#[$doc])* $panel,)*
        }

        impl Panel {
            /// Every panel; those of a side in their order from the edge.
            pub const ALL: &[Self] = &[$(Self::$panel,)*];

            /// Its name in `theme.toml`.
            pub const fn name(self) -> &'static str {
                match self { $(Self::$panel => $name,)* }
            }

            const fn side(self) -> Side {
                match self { $(Self::$panel => Side::$side,)* }
            }

            /// The smallest, the usual and the largest size.
            const fn sizes(self) -> [f32; 3] {
                match self { $(Self::$panel => $sizes,)* }
            }
        }
    };
}

panels! {
    /// The folders.
    Folders = "folders", Left, [40.0, 68.0, 400.0];
    /// The chat list, or a forum's topics.
    Chats = "chats", Left, [160.0, 300.0, 1200.0];
    /// A profile, a search and what else opens beside the chat.
    Info = "info", Right, [200.0, 340.0, 1200.0];
    /// The open chat's name and buttons.
    Header = "header", Top, [28.0, 56.0, 200.0];
    /// The open chat's pinned message.
    Pinned = "pinned", Top, [24.0, 44.0, 200.0];
    /// Where messages are written; it grows with the text.
    Composer = "composer", Bottom, [28.0, 50.0, 400.0];
    /// What tgrs is doing, and what went wrong.
    Status = "status", Bottom, [16.0, 24.0, 100.0];
}

/// Where a panel is and what is on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// It is shown; always true for [`Panel::Info`].
    pub visible: bool,
    /// The edge it is at.
    pub side: Side,
    /// Its width at the left or right, or its height at the top or bottom, in logical
    /// pixels.
    pub size: f32,
    /// Among the panels of its side, the lowest at the edge.
    pub order: i32,
    /// The buttons at its left (at the top of [`Panel::Folders`]).
    pub left: Vec<Button>,
    /// The buttons at its right (at the bottom of [`Panel::Folders`]).
    pub right: Vec<Button>,
}

/// How status notices are presented in graphical frontends (`[panels.status] style`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusStyle {
    /// Classic full-width status bar panel at the window edge.
    Bar,
    /// Floating transient toast overlay over the chat canvas.
    Toast,
}

/// Where a floating notice is (`[panels.status] place`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusPlace {
    /// Over the last messages, or at the bottom of the window.
    Bottom,
    /// In the middle of the window.
    Middle,
}

/// How overlays (Settings, Main Menu, Pickers, Search) are presented (`[panels.info] mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoMode {
    /// Classic side panel beside the chat for every overlay.
    Panel,
    /// Profiles stay in `[panels.info]` as a 3rd column; other overlays open in a centered dimmed modal layer.
    Modal,
}

/// The lines of Settings and of what else is chosen from (`[panels.info] rows`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoRows {
    /// What each does is explained under it.
    Explained,
    /// Each is one line, with what is set at its right, as in Telegram Desktop.
    Plain,
}

/// How a profile is shown (`[panels.info] profile`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InfoProfile {
    /// Its fields, and under them one kind of its media.
    #[default]
    Fields,
    /// A cover with what there is to do, its fields, how many media of each kind there are and
    /// the members, as in Telegram Desktop; a kind of media is a page of its own.
    Sections,
}

const STATUS_STYLES: &[(&str, StatusStyle)] =
    &[("bar", StatusStyle::Bar), ("toast", StatusStyle::Toast)];
const STATUS_PLACES: &[(&str, StatusPlace)] = &[
    ("bottom", StatusPlace::Bottom),
    ("middle", StatusPlace::Middle),
];
const INFO_MODES: &[(&str, InfoMode)] = &[("panel", InfoMode::Panel), ("modal", InfoMode::Modal)];
const INFO_ROWS: &[(&str, InfoRows)] = &[
    ("explained", InfoRows::Explained),
    ("plain", InfoRows::Plain),
];
const INFO_PROFILES: &[(&str, InfoProfile)] = &[
    ("fields", InfoProfile::Fields),
    ("sections", InfoProfile::Sections),
];

/// The place of every panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Panels {
    places: Vec<Place>,
    /// How status notices are shown (`[panels.status] style`).
    pub status_style: StatusStyle,
    /// Where a floating one is (`[panels.status] place`).
    pub status_place: StatusPlace,
    /// For how long each of them is (`[panels.status] seconds`).
    pub status_time: Duration,
    /// How non-profile overlays are shown (`[panels.info] mode`).
    pub info_mode: InfoMode,
    /// The lines in them (`[panels.info] rows`).
    pub info_rows: InfoRows,
    /// How profiles are shown (`[panels.info] profile`).
    pub info_profile: InfoProfile,
    /// Profiles tell the ID Telegram knows them by (`[panels.info] ids`).
    pub info_ids: bool,
    /// Keep a compact avatar-only chat strip beside forum topics (`[panels.chats] topics_avatar_strip`).
    pub topics_avatar_strip: bool,
}

/// The names of the buttons a panel has unless the theme lists others.
const fn usual_buttons(panel: Panel) -> (&'static [&'static str], &'static [&'static str]) {
    match panel {
        Panel::Folders => (&["main_menu"], &[]),
        Panel::Header => (&[], &["topics", "search", "pins", "info", "menu"]),
        Panel::Composer => (&["attach", "paste"], &["picker", "silent", "send"]),
        _ => (&[], &[]),
    }
}

/// Whether `panel` can have buttons.
const fn has_buttons(panel: Panel) -> bool {
    matches!(
        panel,
        Panel::Folders | Panel::Chats | Panel::Header | Panel::Composer
    )
}

impl Panels {
    /// The built-in places, with `buttons` as the theme has them.
    pub(super) fn new(buttons: &Buttons) -> Self {
        let list = |names: &[&str]| -> Vec<Button> {
            let buttons = names.iter().filter_map(|name| buttons.get(name));
            buttons.cloned().collect()
        };
        let place = |(order, panel): (usize, &Panel)| {
            let (left, right) = usual_buttons(*panel);
            Place {
                visible: true,
                side: panel.side(),
                size: panel.sizes()[1],
                order: order as i32,
                left: list(left),
                right: list(right),
            }
        };
        Self {
            places: Panel::ALL.iter().enumerate().map(place).collect(),
            status_style: StatusStyle::Toast,
            status_place: StatusPlace::Bottom,
            status_time: Duration::from_secs(5),
            info_mode: InfoMode::Modal,
            info_rows: InfoRows::Explained,
            info_profile: InfoProfile::Fields,
            info_ids: true,
            topics_avatar_strip: true,
        }
    }

    /// Where `panel` is.
    pub fn get(&self, panel: Panel) -> &Place {
        &self.places[panel as usize]
    }

    /// The panels at `side` that are `shown`, from the edge inwards.
    pub fn at(&self, side: Side, shown: impl Fn(Panel) -> bool) -> Vec<Panel> {
        let place = |panel: &Panel| self.get(*panel);
        let here = |panel: &Panel| place(panel).side == side && shown(*panel);
        let mut panels: Vec<Panel> = Panel::ALL.iter().copied().filter(here).collect();
        panels.sort_by_key(|panel| place(panel).order);
        panels
    }

    /// Lays `[panels]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table, buttons: &Buttons) {
        for (name, value) in fields {
            let Some(panel) = Panel::ALL.iter().find(|p| p.name() == name) else {
                reader.skip(&format!("[panels.{name}]"), "is unknown");
                continue;
            };
            if let Some(fields) = reader.table(&format!("panels.{name}"), value) {
                self.read_panel(reader, *panel, fields, buttons);
            }
        }
    }

    fn read_panel(
        &mut self,
        reader: &mut Reader,
        panel: Panel,
        fields: &toml::Table,
        buttons: &Buttons,
    ) {
        let mut extra = toml::Table::new();
        for (name, value) in fields {
            let entry = format!("[panels.{}] {name}", panel.name());
            match (panel, name.as_str()) {
                (Panel::Status, "style") => {
                    self.status_style = reader
                        .choice(&entry, value, STATUS_STYLES)
                        .unwrap_or(self.status_style);
                }
                (Panel::Status, "place") => {
                    self.status_place = reader
                        .choice(&entry, value, STATUS_PLACES)
                        .unwrap_or(self.status_place);
                }
                (Panel::Status, "seconds") => {
                    if let Some(seconds) = reader.number(&entry, value, 0.5, 60.0) {
                        self.status_time = Duration::from_secs_f32(seconds);
                    }
                }
                (Panel::Info, "mode") => {
                    self.info_mode = reader
                        .choice(&entry, value, INFO_MODES)
                        .unwrap_or(self.info_mode);
                }
                (Panel::Info, "rows") => {
                    self.info_rows = reader
                        .choice(&entry, value, INFO_ROWS)
                        .unwrap_or(self.info_rows);
                }
                (Panel::Info, "profile") => {
                    self.info_profile = reader
                        .choice(&entry, value, INFO_PROFILES)
                        .unwrap_or(self.info_profile);
                }
                (Panel::Info, "ids") => {
                    self.info_ids = reader.flag(&entry, value).unwrap_or(self.info_ids);
                }
                (Panel::Chats, "topics_avatar_strip") => {
                    self.topics_avatar_strip = reader
                        .flag(&entry, value)
                        .unwrap_or(self.topics_avatar_strip);
                }
                _ => {
                    extra.insert(name.clone(), value.clone());
                }
            }
        }
        self.places[panel as usize].read(reader, panel, &extra, buttons);
    }
}

impl Place {
    fn read(&mut self, reader: &mut Reader, panel: Panel, fields: &toml::Table, all: &Buttons) {
        // Read `side` first so `size` bounds and horizontal default height match the chosen axis.
        if let Some(value) = fields.get("side") {
            let entry = format!("[panels.{}] side", panel.name());
            let sides = match panel {
                Panel::Chats => ANY_SIDE,
                _ => match panel.side() {
                    Side::Left | Side::Right => BESIDE,
                    Side::Top | Side::Bottom => ACROSS,
                },
            };
            let before = self.side;
            self.side = reader.choice(&entry, value, sides).unwrap_or(self.side);
            if panel == Panel::Chats
                && matches!(before, Side::Left | Side::Right)
                && matches!(self.side, Side::Top | Side::Bottom)
                && !fields.contains_key("size")
            {
                self.size = CHATS_ACROSS_SIZES[1];
            }
        }
        for (name, value) in fields {
            let entry = format!("[panels.{}] {name}", panel.name());
            match name.as_str() {
                "side" => continue,
                // It is there only while something was opened in it
                "visible" if panel == Panel::Info => {
                    reader.skip(&entry, "does nothing: it is hidden until it is needed");
                }
                "order" if panel == Panel::Status => {
                    reader.skip(&entry, "does nothing: it is always at the window's edge");
                }
                "visible" => {
                    self.visible = reader.flag(&entry, value).unwrap_or(self.visible);
                }
                "size" => {
                    let [min, _, max] = match (panel, self.side) {
                        (Panel::Chats, Side::Top | Side::Bottom) => CHATS_ACROSS_SIZES,
                        _ => panel.sizes(),
                    };
                    self.size = reader.number(&entry, value, min, max).unwrap_or(self.size);
                }
                "order" => match value.as_integer().and_then(|n| i32::try_from(n).ok()) {
                    Some(order) => self.order = order,
                    None => reader.skip(&entry, "must be a whole number"),
                },
                "left" | "right" if has_buttons(panel) => {
                    let Some(names) = reader.texts(&entry, value) else {
                        continue;
                    };
                    let mut listed = Vec::new();
                    for name in names {
                        match all.get(&name) {
                            Some(button) => listed.push(button.clone()),
                            None => reader.skip(&format!("{entry}: button {name:?}"), "is unknown"),
                        }
                    }
                    if name == "left" {
                        self.left = listed;
                    } else {
                        self.right = listed;
                    }
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
