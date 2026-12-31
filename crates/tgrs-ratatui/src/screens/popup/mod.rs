//! The popup over the panes: whatever overlay or menu is open in the shared session, as
//! rows to pick from, with a text box above them when it takes text.
//!
//! ```text
//! ┌ Forward to… ───────────────────────────────┐
//! │ Select a destination chat                  │
//! │ › fer▏                                     │
//! │   [ ] Hide sender name (send as copy)      │
//! │ ▸ Ferris                                   │
//! │   Ferris fans                              │
//! └────────────────────────────────────────────┘
//! ```

use std::{io, sync::Arc};
use tgrs_i18n::t;

use crossterm::event::{KeyCode, MouseEvent};
use ratatui::{Frame, layout::Rect};
use tgrs_app::session::{Action as SessionAction, Input, Menu, Session, overlay::Overlay};
use tokio::sync::mpsc::UnboundedSender;

use self::view_model::{Entry, PopupVm};
use crate::{
    app::{
        action::{Action, PopupOp},
        context::AppContext,
        event::Event,
    },
    ui::{
        component_name::ComponentName,
        component_traits::{Component, HandleFocus},
        mouse::{self, MouseHit},
        text_input::TextInput,
    },
};

/// The popup `session` has open, by the name its keys are bound under.
pub fn open_popup(session: &Session) -> Option<ComponentName> {
    match session.menu {
        Some(Menu::Chat { .. } | Menu::OpenChat { .. }) => return Some(ComponentName::ChatActions),
        Some(Menu::Message { .. } | Menu::Send) => return Some(ComponentName::MessageActions),
        None => {}
    }
    Some(match &session.overlay {
        Overlay::None => {
            return session
                .composer
                .picker
                .open
                .then_some(ComponentName::StickerPicker);
        }
        Overlay::ForwardPicker { .. } => ComponentName::Forward,
        Overlay::SendAsPrompt { .. } => ComponentName::SendAs,
        Overlay::SearchMessages { .. } | Overlay::GlobalSearch { .. } => {
            ComponentName::SearchOverlay
        }
        Overlay::PinnedMessages { .. } => ComponentName::PinnedMessagesPopup,
        Overlay::Profile { .. } => ComponentName::Profile,
        Overlay::EditProfile { .. } => ComponentName::EditProfile,
        Overlay::Sessions { .. } => ComponentName::Sessions,
        Overlay::Storage { .. } => ComponentName::Storage,
        Overlay::Downloads => ComponentName::Downloads,
        Overlay::BlockedList { .. } => ComponentName::BlockedList,
        Overlay::PrivacySettings { .. } => ComponentName::Privacy,
        Overlay::NotificationSettings { .. } => ComponentName::NotificationSettings,
        Overlay::Report { .. } => ComponentName::Report,
        Overlay::FindChat { .. } => ComponentName::FindChat,
        Overlay::MainMenu
        | Overlay::Settings(_)
        | Overlay::ReactionPicker { .. }
        | Overlay::LinkPicker { .. }
        | Overlay::Topics
        | Overlay::CommandGuide
        | Overlay::PinConfirm { .. }
        | Overlay::SponsoredInfo { .. } => ComponentName::Picker,
        #[allow(unreachable_patterns)]
        _ => ComponentName::Picker,
    })
}

/// Draws the open overlay or menu and runs what is picked in it.
pub struct Popup {
    app_context: Arc<AppContext>,
    action_tx: Option<UnboundedSender<Action>>,
    /// What it shows, to start over when that changes.
    shown: Option<(ComponentName, String)>,
    /// The highlighted entry; `None` until one is picked: the first of the list.
    selected: Option<usize>,
    /// The text box.
    input: TextInput,
    /// The text changed since it was searched: Enter searches instead of picking.
    typed: bool,
    /// Where it was drawn, for the mouse.
    drawn: Option<view::Drawn>,
}

impl Popup {
    /// The popup, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        Self {
            app_context,
            action_tx: None,
            shown: None,
            selected: None,
            input: TextInput::default(),
            typed: false,
            drawn: None,
        }
    }

    fn view_model(&self) -> Option<PopupVm> {
        let (session, keymap) = (self.app_context.session(), self.app_context.keymap_config());
        view_model::build(&session, keymap)
    }

    /// The highlighted entry of `vm`.
    fn selected_in(&self, vm: &PopupVm) -> usize {
        self.selected
            .unwrap_or_else(|| vm.first())
            .min(vm.entries.len().saturating_sub(1))
    }

    /// Reads the session again: another popup, or a text set by the session.
    fn sync(&mut self) {
        let (shown, text) = {
            let session = self.app_context.session();
            let shown = open_popup(&session).map(|name| {
                // A report asks one question after the other
                let step = match &session.overlay {
                    Overlay::Report { .. } => session.drawer_vm().map(|d| d.subtitle),
                    Overlay::GlobalSearch { .. } => Some(t!("tui-popup-every-chat").to_owned()),
                    _ => None,
                };
                (name, step.unwrap_or_default())
            });
            (shown, session.overlay.input().map(str::to_owned))
        };
        if shown != self.shown {
            self.shown = shown;
            self.selected = None;
            self.typed = false;
            self.input.clear();
        }
        let text = text.unwrap_or_default();
        if self.input.text() != text {
            self.input.set(&text);
        }
    }

    fn run(&self, action: &Action) {
        match action {
            Action::Session(action) => self.app_context.act(action.clone()),
            action => {
                if let Some(tx) = &self.action_tx {
                    let _ = tx.send(action.clone());
                }
            }
        }
    }

    fn close(&self) {
        let (menu, name) = {
            let session = self.app_context.session();
            (session.menu.is_some(), open_popup(&session))
        };
        if name == Some(ComponentName::SendAs) {
            // The prompt may have what named them back
            return self.run(&Action::FilesNotSent);
        }
        self.app_context.act(if menu {
            SessionAction::CloseMenu
        } else {
            SessionAction::CloseOverlay
        });
    }

    fn activate(&self, entry: &Entry) {
        let Some(action) = &entry.action else {
            return;
        };
        self.run(action);
        // The popup would cover what it leads to
        let Action::Session(action) = action else {
            return;
        };
        let jumps = matches!(
            action,
            SessionAction::JumpTo { .. } | SessionAction::JumpToChatMessage { .. }
        );
        if jumps || matches!(action, SessionAction::OpenChat(_)) {
            self.app_context.act(SessionAction::CloseOverlay);
        }
        if jumps {
            self.run(&Action::FocusComponent(ComponentName::Chat));
        }
    }

    fn operate(&mut self, op: PopupOp) {
        let Some(vm) = self.view_model() else {
            return;
        };
        let selected = self.selected_in(&vm);
        let entry = vm.entries.get(selected);
        match op {
            PopupOp::Close => self.close(),
            PopupOp::Next | PopupOp::Previous => {
                self.typed = false;
                self.selected = Some(vm.step(selected, op == PopupOp::Next));
                self.app_context.act(SessionAction::Disarm);
            }
            PopupOp::Confirm => {
                if vm.input.is_some() && (self.typed || entry.is_none()) {
                    self.typed = false;
                    self.selected = None;
                    self.app_context.act(SessionAction::SubmitOverlay);
                } else if let Some(entry) = entry {
                    self.activate(entry);
                }
            }
            PopupOp::Side(index) => {
                if let Some(side) = entry.and_then(|entry| entry.sides.get(index)) {
                    self.app_context.act(side.action.clone());
                }
            }
            PopupOp::Bulk => {
                if let Some(entry) = vm.entries.iter().find(|entry| entry.bulk) {
                    self.activate(entry);
                }
            }
            PopupOp::NextTab | PopupOp::PreviousTab => {
                if let Some(tab) = vm.stepped_tab(op == PopupOp::NextTab) {
                    self.selected = None;
                    self.app_context.act(tab);
                }
            }
        }
    }

    fn key(&mut self, event: Event) {
        let Event::Key(key, modifiers) = event else {
            return;
        };
        // Enter picks in every popup, also in those whose keys don't say so
        if key == KeyCode::Enter {
            return self.operate(PopupOp::Confirm);
        }
        let Some(vm) = self.view_model() else {
            return;
        };
        if vm.input.is_some() {
            if self.input.handle_key(key, modifiers.into()) {
                self.text_changed();
            }
        } else if let Some(index) = vm
            .entries
            .iter()
            .position(|entry| entry.keys.contains(&event))
        {
            self.selected = Some(index);
            self.activate(&vm.entries[index]);
        }
    }

    fn text_changed(&mut self) {
        self.typed = matches!(
            self.shown,
            Some((ComponentName::SearchOverlay | ComponentName::FindChat, _))
        );
        self.selected = None;
        let text = self.input.text().to_owned();
        self.app_context.act(SessionAction::SetOverlayInput(text));
    }
}

impl HandleFocus for Popup {
    fn focus(&mut self) {}

    fn unfocus(&mut self) {}
}

impl Component for Popup {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::SessionChanged => self.sync(),
            Action::SetInput(Input::Overlay, text) => self.input.set(&text),
            Action::Popup(op) => self.operate(op),
            Action::Key(key, modifiers) => self.key(Event::Key(key, modifiers.into())),
            Action::Paste(text) if self.app_context.session().overlay.input().is_some() => {
                self.input.insert(&text);
                self.text_changed();
            }
            _ => {}
        }
    }

    /// The wheel moves the highlight; a click runs the row it's on; a click outside closes.
    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some(drawn) = &self.drawn else {
            return Ok(None);
        };
        match mouse::list_hit(mouse, drawn.popup, 0) {
            MouseHit::Previous => self.operate(PopupOp::Previous),
            MouseHit::Next => self.operate(PopupOp::Next),
            MouseHit::Outside => self.close(),
            MouseHit::Line(line) => {
                if let Some(index) = drawn.entries.get(line).copied().flatten()
                    && let Some(vm) = self.view_model()
                    && let Some(entry) = vm.entries.get(index)
                {
                    self.selected = Some(index);
                    self.activate(entry);
                }
            }
            MouseHit::None => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        self.drawn = self.view_model().map(|vm| {
            let selected = self.selected_in(&vm);
            let look = self.app_context.look();
            let theme = &look.theme;
            view::draw(frame, area, theme, &vm, selected, &self.input)
        });
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
