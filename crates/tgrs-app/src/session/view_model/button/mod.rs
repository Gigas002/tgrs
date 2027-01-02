//! The buttons a theme puts on the panels, as they are now.

use tgrs_assets::Icon;
use tgrs_core::model::ChatKind;

use crate::{
    session::{Action, Menu, Open, Overlay, Session},
    theme::buttons::{BuiltIn, Button, Kind, When},
};

#[cfg(test)]
mod tests;

/// A button as drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonVm {
    /// Its icon.
    pub icon: Option<Icon>,
    /// Its text.
    pub text: Option<String>,
    /// What it opens is open, or what it turns on is on.
    pub active: bool,
    /// It is the main thing to do.
    pub main: bool,
    /// What a click does.
    pub press: Press,
}

/// What a click on a button does.
#[derive(Debug, Clone, PartialEq)]
pub enum Press {
    /// Runs the action.
    Do(Box<Action>),
    /// Opens the menu at the button.
    Menu(Menu),
    /// Opens or closes the emoji, stickers and GIFs at the button.
    Picker,
}

impl Session {
    /// `button` as it is now, or `None` where it has nothing to do.
    pub fn button_vm(&self, button: &Button) -> Option<ButtonVm> {
        let chat_id = self.open_chat_id();
        let kind = || self.store.chat_state(chat_id).map(|chat| chat.kind);
        if button.when == When::Channel && kind() != Some(ChatKind::Channel) {
            return None;
        }
        let written = !self.composer.text.trim().is_empty() || self.composer.editing.is_some();
        let in_chat = (chat_id != 0).then_some(chat_id);
        let run = |action| Press::Do(Box::new(action));
        let open = |what| run(Action::Open(what));
        let (icon, active, press) = match &button.kind {
            Kind::Action(action) => (None, false, Press::Do(action.clone())),
            Kind::BuiltIn(own) => {
                let (icon, active, press) = match own {
                    BuiltIn::MainMenu => {
                        let active =
                            matches!(self.overlay, Overlay::MainMenu | Overlay::Settings(_));
                        (Icon::Menu, active, open(Open::MainMenu))
                    }
                    BuiltIn::Topics => {
                        let chat_id = in_chat.filter(|_| self.store.open_chat_is_forum())?;
                        let active = self.sidebar.forum_chat_id == Some(chat_id);
                        let press = run(Action::ToggleForumTopics(chat_id));
                        (Icon::Topics, active, press)
                    }
                    BuiltIn::Search => {
                        in_chat?;
                        let active = matches!(self.overlay, Overlay::SearchMessages { .. });
                        (Icon::Search, active, open(Open::SearchMessages))
                    }
                    BuiltIn::Pins => {
                        in_chat?;
                        let active = matches!(self.overlay, Overlay::PinnedMessages { .. });
                        (Icon::Pin, active, open(Open::PinnedMessages))
                    }
                    BuiltIn::Info => {
                        let chat_id = in_chat?;
                        let active = matches!(
                            self.overlay,
                            Overlay::Profile { chat_id: shown, .. } if shown == chat_id
                        );
                        (Icon::Info, active, open(Open::Profile(chat_id)))
                    }
                    BuiltIn::Menu => {
                        let chat_id = in_chat?;
                        (Icon::More, false, Press::Menu(Menu::OpenChat { chat_id }))
                    }
                    BuiltIn::Attach => {
                        in_chat?;
                        (Icon::Attach, false, run(Action::PickFiles))
                    }
                    BuiltIn::Paste => {
                        in_chat?;
                        (Icon::Paste, false, run(Action::PasteAttachment))
                    }
                    BuiltIn::Picker => {
                        in_chat?;
                        (Icon::Emoji, self.composer.picker.open, Press::Picker)
                    }
                    BuiltIn::Silent => {
                        in_chat?;
                        let silent = self.composer.silent;
                        let icon = if silent { Icon::BellOff } else { Icon::Bell };
                        (icon, silent, run(Action::ToggleSilent))
                    }
                    BuiltIn::Send => {
                        in_chat?;
                        (Icon::Send, false, run(Action::SendComposer))
                    }
                };
                // A text alone replaces the icon
                let own = button.text.is_none().then_some(icon);
                (own, active, press)
            }
        };
        Some(ButtonVm {
            icon: button.icon.or(icon),
            text: button.text.clone(),
            active,
            main: button.kind == Kind::BuiltIn(BuiltIn::Send)
                && (button.when != When::Typed || written),
            press,
        })
    }

    /// Those of `buttons` that have something to do now, in their order.
    pub fn buttons_vm(&self, buttons: &[Button]) -> Vec<ButtonVm> {
        buttons.iter().filter_map(|b| self.button_vm(b)).collect()
    }
}
