//! The buttons of the panels: tgrs's own, and those of `[buttons]`, which run an action of
//! tgrs. A theme never runs a program: it may be someone else's.

use std::collections::BTreeMap;

use tgrs_assets::Icon;

use super::reader::Reader;
use crate::session::{Action, Open};

#[cfg(test)]
mod tests;

/// The names a button's `action` can have, and what they do.
pub fn actions() -> Vec<(&'static str, Action)> {
    vec![
        ("focus_search", Action::FocusChatFilter),
        ("global_search", Action::Open(Open::GlobalSearch)),
        ("find_chat", Action::Open(Open::FindChat)),
        ("saved_messages", Action::OpenSavedMessages),
        ("toggle_archive", Action::ToggleArchiveFolder),
        ("next_chat", Action::StepChat(1)),
        ("previous_chat", Action::StepChat(-1)),
        ("next_folder", Action::StepFolder(1)),
        ("previous_folder", Action::StepFolder(-1)),
        ("mark_read", Action::MarkOpenChatRead),
        ("next_mention", Action::JumpNextMention),
        ("next_reaction", Action::JumpNextUnreadReaction),
        ("scroll_down", Action::ScrollDownOrReturn(true)),
        ("downloads", Action::Open(Open::Downloads)),
        ("sessions", Action::Open(Open::Sessions)),
        ("storage", Action::Open(Open::Storage)),
        ("privacy", Action::Open(Open::Privacy)),
        ("blocked", Action::Open(Open::BlockedList)),
        ("edit_profile", Action::Open(Open::EditProfile)),
        (
            "notification_settings",
            Action::Open(Open::NotificationSettings(None)),
        ),
        ("shortcuts", Action::Open(Open::CommandGuide)),
    ]
}

macro_rules! built_in {
    ($($(#[$doc:meta])* $button:ident = $name:literal,)*) => {
        /// A button of tgrs's own.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum BuiltIn {
            $($(#[$doc])* $button,)*
        }

        impl BuiltIn {
            /// Every one.
            pub const ALL: &[Self] = &[$(Self::$button,)*];

            /// Its name in `theme.toml`.
            pub const fn name(self) -> &'static str {
                match self { $(Self::$button => $name,)* }
            }
        }
    };
}

built_in! {
    /// Opens the main menu.
    MainMenu = "main_menu",
    /// Shows a forum's topics; only in a forum.
    Topics = "topics",
    /// Searches the open chat.
    Search = "search",
    /// The open chat's pinned messages.
    Pins = "pins",
    /// The open chat's profile.
    Info = "info",
    /// The open chat's menu.
    Menu = "menu",
    /// Picks files to send.
    Attach = "attach",
    /// Attaches what is on the clipboard.
    Paste = "paste",
    /// Emoji, stickers and GIFs.
    Picker = "picker",
    /// Whether the next message is silent.
    Silent = "silent",
    /// Sends the message.
    Send = "send",
}

/// A button in a panel's list.
#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    /// What it does.
    pub kind: Kind,
    /// Its icon; `None` for a built-in's own, or for a button with only a text.
    pub icon: Option<Icon>,
    /// Its text, instead of or beside the icon.
    pub text: Option<String>,
    /// When it is there.
    pub when: When,
}

/// When a button is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum When {
    /// Always, if it has something to do.
    #[default]
    Always,
    /// In channels.
    Channel,
    /// Always, but it is the main thing to do only once something is written: until then it
    /// keeps its place and looks like the others.
    Typed,
}

const WHENS: [(&str, When); 3] = [
    ("always", When::Always),
    ("channel", When::Channel),
    ("typed", When::Typed),
];

/// What a button does.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// What tgrs's own does.
    BuiltIn(BuiltIn),
    /// An action of [`actions`].
    Action(Box<Action>),
}

/// Every button a panel can list, by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Buttons(BTreeMap<String, Button>);

impl Default for Buttons {
    fn default() -> Self {
        let button = |button: &BuiltIn| {
            let own = Button {
                kind: Kind::BuiltIn(*button),
                icon: None,
                text: None,
                when: When::Always,
            };
            (button.name().to_owned(), own)
        };
        Self(BuiltIn::ALL.iter().map(button).collect())
    }
}

impl Buttons {
    /// The button called `name`.
    pub fn get(&self, name: &str) -> Option<&Button> {
        self.0.get(name)
    }

    /// Lays `[buttons]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            if let Some(fields) = reader.table(&format!("buttons.{name}"), value) {
                self.read_button(reader, name, fields);
            }
        }
    }

    fn read_button(&mut self, reader: &mut Reader, name: &str, fields: &toml::Table) {
        let (mut icon, mut text, mut action) = (None, None, None);
        let mut when = self.0.get(name).map_or(When::Always, |own| own.when);
        for (field, value) in fields {
            let entry = format!("[buttons.{name}] {field}");
            match field.as_str() {
                "icon" => {
                    let icons: Vec<_> = Icon::ALL.iter().map(|i| (i.name(), *i)).collect();
                    icon = reader.choice(&entry, value, &icons);
                }
                "text" => text = reader.text(&entry, value),
                "when" => when = reader.choice(&entry, value, &WHENS).unwrap_or(when),
                "action" => {
                    let actions = actions();
                    let names: Vec<_> = (0..actions.len()).map(|at| (actions[at].0, at)).collect();
                    let chosen = reader.choice(&entry, value, &names);
                    action = chosen.map(|at| actions[at].1.clone());
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
        let kind = match (action, self.0.get(name)) {
            (Some(action), _) => Kind::Action(Box::new(action)),
            (None, Some(own)) => own.kind.clone(),
            (None, None) => {
                reader.skip(&format!("[buttons.{name}]"), "needs an action");
                return;
            }
        };
        if matches!(kind, Kind::Action(_)) && icon.is_none() && text.is_none() {
            reader.skip(&format!("[buttons.{name}]"), "needs an icon or a text");
            return;
        }
        let button = Button {
            kind,
            icon,
            text,
            when,
        };
        self.0.insert(name.to_owned(), button);
    }
}
