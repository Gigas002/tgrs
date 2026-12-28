//! `TelegramApp`: the egui view over one shared [`Session`]. Every frame it draws the
//! session's view models and collects what was clicked and typed as [`Action`]s, which it
//! then runs, applying the returned [`Effects`]. What only egui needs stays here: the
//! timeline's scroll state, where the menu is, and which pictures to forget.

use std::{collections::HashMap, sync::Arc, sync::mpsc::Receiver};

use egui::{Align, Context, Frame, Id, Layout, Margin, Pos2, Ui, ViewportCommand};
use tgrs_app::{
    bridge::{BackendCommand, BackendEvent},
    clipboard,
    session::{
        Action, Effects, Input, Session, SessionConfig, SystemClock,
        shortcuts::format_text,
        timeline::{TimelineChange, TimelineScroll},
    },
    settings::SharedSettings,
    theme::{Theme, panels, watch::Change},
};
use tgrs_client::store::Store;
use tgrs_egui_ui::{
    atoms::{
        label::{line, text},
        picture,
        text_box::{Look, select, selection, text_box},
    },
    molecules::list::ListState,
    tokens::{NightPalette, Size, install_fonts},
};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    design,
    keys::{self, Pressed},
    screens::panel_at,
};

/// The menu open on a chat or a message.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OpenMenu {
    /// Where the pointer was.
    pub(crate) at: Pos2,
    /// It isn't drawn yet: its first entry takes the focus.
    pub(crate) new: bool,
    /// What had the focus before.
    pub(crate) before: Option<Id>,
}

/// The app in its window.
pub struct TelegramApp {
    pub(crate) settings: SharedSettings,
    pub(crate) session: Session,
    commands: UnboundedSender<BackendCommand>,
    events: Receiver<BackendEvent>,
    /// What this frame's clicks and keys do, in order.
    pub(crate) out: Vec<Action>,
    pub(crate) timeline: ListState,
    pub(crate) menu: Option<OpenMenu>,
    /// The password is shown.
    pub(crate) show_secret: bool,
    /// Pictures decoded for the open chat: their addresses, by message.
    pub(crate) minithumbnails: HashMap<i64, Option<Arc<[u8]>>>,
    /// The addresses of the pictures loaded from files.
    pub(crate) files: std::collections::HashSet<String>,
    window_title: String,
    /// What `theme.toml` holds each time it changes.
    themes: Receiver<Change>,
    /// The theme to draw the next pass with, when its fonts are there.
    next_theme: Option<Theme>,
    /// Input waiting to be focused once its widget is drawn (e.g. on a newly opened modal).
    pub(crate) pending_focus: Option<Input>,
}

/// What egui calls the text box of `input`.
pub(crate) fn input_id(input: Input) -> Id {
    Id::unique(("tgrs-input", input as u8))
}

impl TelegramApp {
    /// The app over the backend that takes `commands` and reports `events`; `themes` tells
    /// when the theme changed.
    pub fn new(
        settings: SharedSettings,
        store: Arc<Store>,
        commands: UnboundedSender<BackendCommand>,
        events: Receiver<BackendEvent>,
        themes: Receiver<Change>,
    ) -> Self {
        let session = Session::new(store, SessionConfig::from(&settings), Arc::new(SystemClock));
        Self {
            settings,
            session,
            commands,
            events,
            out: Vec::new(),
            timeline: ListState::default(),
            menu: None,
            show_secret: false,
            minithumbnails: HashMap::new(),
            files: std::collections::HashSet::new(),
            window_title: String::new(),
            themes,
            next_theme: None,
            pending_focus: None,
        }
    }

    /// Runs `action` through the session and applies what it asks for.
    pub(crate) fn dispatch(&mut self, action: Action, ctx: &Context) {
        let effects = self.session.update(action);
        self.apply(effects, ctx);
        ctx.request_repaint();
    }

    fn apply(&mut self, fx: Effects, ctx: &Context) {
        for command in fx.commands {
            let _ = self.commands.send(command);
        }
        match fx.timeline {
            Some(TimelineChange::Reset { len }) => {
                self.timeline.reset(len);
                self.forget_minithumbnails(ctx);
            }
            Some(TimelineChange::Spliced { start, old, new }) => {
                self.timeline.splice(start, old, new);
            }
            None => {}
        }
        match fx.scroll {
            Some(TimelineScroll::Row(row)) => self.timeline.reveal(row),
            Some(TimelineScroll::Bottom) => self.timeline.to_end(),
            None => {}
        }
        for (input, value) in fx.inputs {
            select(ctx, input_id(input), &value, value.len()..value.len());
        }
        if let Some(input) = fx.focus {
            self.pending_focus = Some(input);
            ctx.memory_mut(|memory| memory.request_focus(input_id(input)));
        }
        if fx.media_evicted {
            self.forget_minithumbnails(ctx);
            for uri in self.files.drain() {
                ctx.forget_image(&uri);
            }
        }
    }

    fn forget_minithumbnails(&mut self, ctx: &Context) {
        for (message_id, _) in self.minithumbnails.drain() {
            ctx.forget_image(&minithumbnail_uri(message_id));
        }
    }

    /// Lets what the backend reported happen.
    fn listen(&mut self, ctx: &Context) {
        while let Ok(event) = self.events.try_recv() {
            self.dispatch(Action::Backend(event), ctx);
        }
        self.follow_theme(ctx);
    }

    /// Draws with the theme the file has now.
    fn follow_theme(&mut self, ctx: &Context) {
        if let Some(theme) = self.next_theme.take() {
            design::install(ctx, &theme);
            // Drawn again from the file, which may have changed too
            if let Some(path) = &self.settings.theme.background.image {
                ctx.forget_image(&picture::uri(path));
            }
            self.settings.theme = theme;
            self.timeline.changed_all();
        }
        while let Ok(change) = self.themes.try_recv() {
            self.session.tell_theme(&change);
            if let Change::Theme(theme, _) = change {
                // egui has new fonts in the next pass, and panics without a text's font
                let before = self.next_theme.as_ref().unwrap_or(&self.settings.theme);
                if !before.fonts.same_files(&theme.fonts) {
                    install_fonts(ctx, design::fonts(&theme));
                }
                self.next_theme = Some(*theme);
            }
            ctx.request_repaint();
        }
    }

    /// Takes the session's keys out of `input` and does what they are for.
    fn take_keys(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        let id = input_id(Input::Composer);
        let focused = ctx.memory(|memory| memory.has_focus(id));
        let composer = focused.then(|| self.session.composer.text.clone());
        let Pressed {
            actions,
            marks,
            paste,
        } = keys::take(input, composer.as_deref());
        for action in actions {
            self.dispatch(action, ctx);
        }
        if let (Some(marks), Some(written)) = (marks, composer) {
            let selected = selection(ctx, id, &written);
            let (written, selected) = format_text(&written, selected, marks);
            select(ctx, id, &written, selected);
            self.dispatch(Action::SetComposerText(written), ctx);
        }
        if paste && let Some(text) = clipboard::text() {
            input.events.push(egui::Event::Paste(text));
        }
    }

    /// Asks for a picture in a file to be drawn, and remembers to forget it later.
    pub(crate) fn picture(&mut self, path: &std::path::Path) -> egui::ImageSource<'static> {
        self.files.insert(picture::uri(path));
        picture::file(path)
    }

    /// The text box of `input` in one line, holding `value`. Typing in it and `Enter` are
    /// the session's to handle.
    pub(crate) fn text_box(
        &mut self,
        ui: &mut Ui,
        input: Input,
        value: &str,
        placeholder: &str,
        look: Look,
    ) {
        type Typed = fn(String) -> Action;
        let (typed, enter): (Typed, Option<Action>) = match input {
            Input::Auth => (Action::SetAuthInput, Some(Action::SubmitAuth)),
            Input::AuthSecondary => (Action::SetAuthSecondary, Some(Action::SubmitAuth)),
            Input::AuthCountrySearch => (Action::SetAuthCountryQuery, None),
            Input::ChatFilter => (Action::SetChatFilter, None),
            Input::Overlay => (Action::SetOverlayInput, Some(Action::SubmitOverlay)),
            Input::Composer => (Action::SetComposerText, Some(Action::SendComposer)),
        };
        let mut value = value.to_owned();
        let response = text_box(ui, input_id(input), &mut value, placeholder, look);
        if self.pending_focus.take_if(|i| *i == input).is_some() {
            response.request_focus();
        }
        if response.changed() {
            self.out.push(typed(value));
        }
        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            // egui takes the focus away with Enter
            response.request_focus();
            self.out.extend(enter);
        }
    }

    fn status(&self, ui: &mut Ui) {
        let panels = &self.settings.theme.panels;
        let Some(status) = self.session.status_shown(panels) else {
            return;
        };
        let color = if status.is_error {
            NightPalette::danger()
        } else {
            NightPalette::text_secondary()
        };
        let frame = Frame::new()
            .fill(NightPalette::surface())
            .inner_margin(Margin::symmetric(12, 0));
        let place = panels.get(panels::Panel::Status);
        let panel = panel_at(place.side, "status").exact_size(place.size);
        panel.frame(frame).show(ui, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                line(ui, text(&status.text, Size::small(), color));
            });
        });
    }

    fn status_toast(&self, ui: &mut Ui) {
        let panels = &self.settings.theme.panels;
        let Some(status) = self.session.status_toast(panels) else {
            return;
        };
        let (bg, fg) = if status.is_error {
            (NightPalette::danger(), NightPalette::on_accent())
        } else {
            (
                NightPalette::surface_elevated(),
                NightPalette::text_primary(),
            )
        };
        egui::Area::new(egui::Id::unique("tgrs-status-toast"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -18.0))
            .interactable(false)
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(bg)
                    .stroke(egui::Stroke::new(1.0, NightPalette::popover_border()))
                    .corner_radius(Size::pill())
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        line(ui, text(&status.text, Size::small(), fg));
                    });
            });
    }

    /// Draws the whole app and does what was asked for in it.
    pub fn show(&mut self, ui: &mut Ui) {
        self.status(ui);
        if self.session.auth.is_ready() {
            self.beside(ui);
            self.chat(ui);
            self.modal_overlay(ui);
        } else {
            self.sign_in(ui);
        }
        self.status_toast(ui);
        self.context_menu(ui);

        let dropped: Vec<String> = ui.input(|i| {
            let files = i.raw.dropped_files.iter();
            files
                .map(|file| file.path().display().to_string())
                .collect()
        });
        if !dropped.is_empty() {
            self.out.push(Action::DropFiles(dropped));
        }
        for action in std::mem::take(&mut self.out) {
            self.dispatch(action, ui.ctx());
        }
        if self.session.menu.is_none()
            && let Some(menu) = self.menu.take()
            && let Some(before) = menu.before
        {
            let ctx = ui.ctx();
            ctx.memory_mut(|memory| {
                if memory
                    .focused()
                    .is_none_or(|id| ctx.read_response(id).is_none())
                {
                    memory.request_focus(before);
                }
            });
        }

        let title = self.session.window_title();
        if self.window_title != title {
            ui.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }
}

/// What egui calls the minithumbnail of a message.
pub(crate) fn minithumbnail_uri(message_id: i64) -> String {
    format!("bytes://minithumbnail/{message_id}")
}

impl eframe::App for TelegramApp {
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        self.take_keys(ctx, input);
    }

    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.listen(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
