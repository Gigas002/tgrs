//! The menu opened on a chat, a message, or the send button: a right-click menu in a GUI,
//! a popup in the TUI.

use tgrs_assets::Icon;
use tgrs_i18n::t;

use crate::{
    session::{Action, Menu, Session},
    theme::{
        icons::shared,
        menus::{Words, items::List},
    },
};

pub(super) use chat::chat_command_icon;
pub use message::QUICK_REACTIONS;
pub(super) use message::STRIP_REACTIONS;

mod chat;
mod message;

/// An entry of the menu.
#[derive(Debug, Clone)]
pub struct MenuItem {
    /// Leading SVG icon, if any.
    pub icon: Option<Icon>,
    /// What it says.
    pub label: String,
    /// It deletes or leaves (drawn in the danger colour).
    pub danger: bool,
    /// It waits for the click that confirms it.
    pub armed: bool,
    /// What a click does.
    pub action: Action,
    /// A line parts it from the entry over it.
    pub divided: bool,
    /// The entries of the menu it opens beside itself, instead of doing `action`.
    pub submenu: Vec<Self>,
}

/// The menu as drawn.
#[derive(Debug, Clone)]
pub struct MenuVm {
    /// Quick reactions (messages only): `(emoji, action)`.
    pub reactions: Vec<(&'static str, Action)>,
    /// They are over the menu, with an arrow at their end that does this; an entry does it
    /// otherwise.
    pub more_reactions: Option<Action>,
    /// The entries.
    pub items: Vec<MenuItem>,
}

fn item(icon: Option<Icon>, label: impl Into<String>, action: Action) -> MenuItem {
    MenuItem {
        icon,
        label: label.into(),
        danger: false,
        armed: false,
        divided: false,
        action,
        submenu: Vec::new(),
    }
}

fn danger(icon: Option<Icon>, label: impl Into<String>, action: Action) -> MenuItem {
    MenuItem {
        danger: true,
        ..item(icon, label, action)
    }
}

/// The entries `made` of each item of `list`, with its lines between them.
fn listed<T: Copy>(list: &List<T>, mut made: impl FnMut(T, &mut Vec<MenuItem>)) -> Vec<MenuItem> {
    let mut items = Vec::new();
    // A line is drawn only once there is something under it
    let mut line = false;
    for item in list {
        let at = items.len();
        match item {
            Some(item) => made(*item, &mut items),
            None => line = at > 0,
        }
        if let Some(first) = items.get_mut(at) {
            first.divided = std::mem::take(&mut line);
        }
    }
    items
}

/// `text` with its first letter in upper case.
pub(super) fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

impl Session {
    /// The open menu as drawn. Text selected with the mouse in the message it is of can be
    /// copied and quoted.
    pub fn menu_vm(&self) -> Option<MenuVm> {
        let mut vm = match self.menu? {
            Menu::Chat { chat_id } => self.chat_menu_vm(chat_id, &self.config.menus.chat),
            Menu::OpenChat { chat_id } => self.chat_menu_vm(chat_id, &self.config.menus.open_chat),
            Menu::Message { message_id, .. } => {
                let msg = self.timeline.message(message_id)?;
                self.message_menu_vm(msg)
            }
            Menu::Send => {
                #[allow(unused_mut)]
                let mut items = vec![item(
                    Some(Icon::BellOff),
                    t!("composer-send-silent"),
                    Action::SendComposerSilent,
                )];
                #[cfg(feature = "scheduled-messages")]
                {
                    items.push(item(
                        Some(Icon::Schedule),
                        t!("composer-schedule-message"),
                        Action::Open(crate::session::Open::SchedulePrompt),
                    ));
                    items.push(item(
                        Some(Icon::Calendar),
                        t!("composer-view-scheduled"),
                        Action::Open(crate::session::Open::ScheduledMessages),
                    ));
                    items.push(item(
                        Some(Icon::Stash),
                        t!("composer-stash-draft"),
                        Action::StashComposer,
                    ));
                }
                MenuVm {
                    reactions: Vec::new(),
                    more_reactions: None,
                    items,
                }
            }
        };
        for item in &mut vm.items {
            item.icon = item.icon.map(|icon| self.icon(icon));
            for item in &mut item.submenu {
                item.icon = item.icon.map(|icon| self.icon(icon));
            }
        }
        Some(vm)
    }

    /// `icon`, or the one that stands for its thing while not each has its own.
    pub(super) fn icon(&self, icon: Icon) -> Icon {
        self.icon_or(icon, shared(icon))
    }

    /// What an entry says: `own`, or `telegram` with the words of Telegram Desktop.
    fn words(&self, own: &'static str, telegram: &'static str) -> &'static str {
        match self.config.menus.words {
            Words::Own => own,
            Words::Telegram => telegram,
        }
    }

    /// `own` where each thing has an icon of its own, and `shared` elsewhere.
    pub(super) const fn icon_or(&self, own: Icon, shared: Icon) -> Icon {
        if self.config.own_icons { own } else { shared }
    }
}

#[cfg(test)]
mod tests;
