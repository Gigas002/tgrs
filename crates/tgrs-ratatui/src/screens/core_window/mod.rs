//! The root screen: the side panes (the chat list, the archive, a forum's topics) left of
//! the chat, the reply line and the composer under it, and the open popup over them all.
//! It draws nothing itself: it lays the panes out and draws their screens.
//!
//! ```text
//! ┌ Chats ───┐┌ Topics ┐┌ Ferris ─────────────────┐
//! │          ││        ││                         │
//! │          ││        │└─────────────────────────┘
//! │          ││        │ Replying to: hello
//! │          ││        │┌ Message Ferris ─────────┐
//! └──────────┘└────────┘└─────────────────────────┘
//! ```

use crate::{
    app::action::{Action, PopupOp},
    app::context::AppContext,
    app::error::AppError,
    app::event::Event,
    config::theme::Pane,
    screens::{
        archive_list_window::ArchiveListWindow,
        chat_list_window::ChatListWindow,
        chat_window::ChatWindow,
        command_guide::CommandGuide,
        file_upload_explorer::FileUploadExplorer,
        leader_menu::LeaderMenu,
        popup::{Popup, open_popup},
        prompt_window::PromptWindow,
        sticker_picker::StickerPicker,
        topic_list_window::TopicListWindow,
    },
    settings::{ActionBinding, Look},
    ui::component_name::ComponentName,
    ui::component_traits::{Component, HandleFocus},
    ui::{
        MAX_CHAT_LIST_SIZE, MAX_PROMPT_SIZE, MAX_SIDE_PANES_SIZE, MIN_CHAT_LIST_SIZE,
        MIN_PROMPT_SIZE,
    },
};
use crossterm::event::{MouseButton, MouseEventKind};
use ratatui::layout::Rect;
use std::{collections::HashMap, io, sync::Arc};
use tgrs_app::session::{
    Action as SessionAction, ChatOp, Input, Menu, MessageOp, Open, Session, overlay::Overlay,
};
use tgrs_app::theme::panels::{Panel, Side};
use tgrs_i18n::t;
use tokio::sync::mpsc::UnboundedSender;

use super::reply_message::ReplyMessage;

/// `CoreWindow` is a struct that represents the core window of the application.
/// It is responsible for managing the layout and rendering of the core window.
pub struct CoreWindow {
    /// The application context.
    app_context: Arc<AppContext>,
    /// The name of the `CoreWindow`.
    name: String,
    /// An unbounded sender that send action for processing.
    action_tx: Option<UnboundedSender<Action>>,
    /// A map of components that are part of the `CoreWindow`.
    components: HashMap<ComponentName, Box<dyn Component>>,
    /// A flag indicating whether the `CoreWindow` should be displayed as a
    /// smaller version of itself.
    small_area: bool,
    /// The size of the prompt component.
    size_prompt: u16,
    /// Rows added to the prompt by hand (Alt+Up/Down), on top of the rows
    /// its text needs.
    prompt_extra_rows: u16,
    /// The pane focused when a popup opened, focused again when it closes.
    focus_before_popup: Option<ComponentName>,
    /// The size of the message reply component.
    size_message_reply: u16,
    /// The size of the chat list component.
    size_chat_list: u16,
    /// The size of the topic list, shown while the open chat is a forum; 0 hides it.
    size_topic_list: u16,
    /// The size of the archived chats when shown.
    size_archive_list: u16,
    /// Whether the archived chats are shown, after opening the archive row.
    archive_list_shown: bool,
    /// The name of the component that currently has focus. It is an optional
    /// value because no component may have focus. The focus is a component
    /// inside the `CoreWindow`.
    component_focused: Option<ComponentName>,
    /// Indicates whether the `CoreWindow` is focused or not.
    focused: bool,
    /// The popup drawn over the window, if any; only one is shown at a time.
    active_popup: Option<ComponentName>,
    /// Last known screen areas for focusable sections (chat list, chat, prompt) for click-to-focus.
    last_focusable_areas: HashMap<ComponentName, Rect>,
    /// The look the panes were last laid out for.
    look: Arc<Look>,
}

/// Does what `action` asks for `chat_id`: a command, its menu, its profile or its place among
/// the pinned chats. A command that can't be undone waits in the menu for a confirmation.
pub(super) fn act_on_chat(app_context: &AppContext, chat_id: i64, action: &Action) {
    let menu = SessionAction::OpenMenu(Menu::Chat { chat_id });
    match action {
        Action::SelectedChat(command) => {
            let run = Session::chat_command(chat_id, *command);
            if matches!(run, SessionAction::Confirm { .. }) {
                app_context.act(menu);
            }
            app_context.act(run);
        }
        Action::ShowProfile => app_context.act(SessionAction::Open(Open::Profile(chat_id))),
        Action::MovePinnedChat(up) => {
            app_context.act(SessionAction::Chat(ChatOp::MovePin(*up), chat_id));
        }
        _ => app_context.act(menu),
    }
}

/// The chat list's width at first, in percent; 0 where the theme hides it.
fn chat_list_size(look: &Look) -> u16 {
    if look.panels.get(Panel::Chats).visible {
        look.panes.chats
    } else {
        0
    }
}

impl CoreWindow {
    /// Create a new instance of the `CoreWindow` struct.
    ///
    /// # Arguments
    /// * `app_context` - An Arc wrapped AppContext struct.
    ///
    /// # Returns
    /// * `Self` - The new instance of the `CoreWindow` struct.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let components_iter: Vec<(ComponentName, Box<dyn Component>)> = vec![
            (
                ComponentName::ChatList,
                ChatListWindow::new(Arc::clone(&app_context))
                    .with_name(ComponentName::ChatList.to_string())
                    .new_boxed(),
            ),
            (
                ComponentName::ArchiveList,
                ArchiveListWindow::new(Arc::clone(&app_context))
                    .with_name(ComponentName::ArchiveList.to_string())
                    .new_boxed(),
            ),
            (
                ComponentName::TopicList,
                TopicListWindow::new(Arc::clone(&app_context))
                    .with_name(ComponentName::TopicList.to_string())
                    .new_boxed(),
            ),
            (
                ComponentName::Chat,
                ChatWindow::new(Arc::clone(&app_context))
                    .with_name(ComponentName::Chat.to_string())
                    .new_boxed(),
            ),
            (
                ComponentName::Prompt,
                PromptWindow::new(Arc::clone(&app_context))
                    .with_name(ComponentName::Prompt.to_string())
                    .new_boxed(),
            ),
            (
                ComponentName::ReplyMessage,
                ReplyMessage::new(Arc::clone(&app_context))
                    .with_name(ComponentName::ReplyMessage.to_string())
                    .new_boxed(),
            ),
            (
                ComponentName::CommandGuide,
                CommandGuide::new(Arc::clone(&app_context))
                    .with_name(ComponentName::CommandGuide.to_string())
                    .new_boxed(),
            ),
            (
                ComponentName::LeaderMenu,
                LeaderMenu::new(Arc::clone(&app_context))
                    .with_name(ComponentName::LeaderMenu.to_string())
                    .new_boxed(),
            ),
            // Every overlay and menu of the shared session
            (
                ComponentName::Picker,
                Popup::new(Arc::clone(&app_context)).new_boxed(),
            ),
            (
                ComponentName::StickerPicker,
                StickerPicker::new(Arc::clone(&app_context))
                    .with_name(ComponentName::StickerPicker.to_string())
                    .new_boxed(),
            ),
            (
                ComponentName::FileUploadExplorer,
                FileUploadExplorer::new(Arc::clone(&app_context))
                    .with_name(ComponentName::FileUploadExplorer.to_string())
                    .new_boxed(),
            ),
        ];

        let app_context = app_context;
        let name = "".to_string();
        let action_tx = None;
        let components: HashMap<ComponentName, Box<dyn Component>> =
            components_iter.into_iter().collect();
        let size_message_reply = 3;
        let look = app_context.look();
        let small_area = false;
        // Some pane always has the focus; the chat list to start with, if it is shown
        let component_focused = None;
        let focused = true;
        let last_focusable_areas = HashMap::new();

        let mut window = CoreWindow {
            app_context,
            name,
            action_tx,
            components,
            size_chat_list: chat_list_size(&look),
            size_topic_list: look.panes.topics,
            size_archive_list: look.panes.archive,
            archive_list_shown: false,
            size_prompt: look.panes.composer,
            prompt_extra_rows: 0,
            focus_before_popup: None,
            size_message_reply,
            small_area,
            component_focused,
            focused,
            active_popup: None,
            last_focusable_areas,
            look,
        };
        window.focus_only(component_focused);
        window
    }
    /// Set the name of the `CoreWindow`.
    ///
    /// # Arguments
    /// * `name` - The name of the `CoreWindow`.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `CoreWindow`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    /// Set small area flag.
    ///
    /// # Arguments
    /// * `small_area` - A flag indicating whether the `CoreWindow` should be displayed as a
    pub fn with_small_area(&mut self, small_area: bool) {
        self.small_area = small_area;
    }

    /// Lays the panes out anew if the theme says something else about them than before;
    /// otherwise they stay as they were resized.
    fn follow_look(&mut self) {
        let look = self.app_context.look();
        let before = std::mem::replace(&mut self.look, Arc::clone(&look));
        let chats = chat_list_size(&look);
        if before.panes == look.panes && chat_list_size(&before) == chats {
            return;
        }
        self.size_chat_list = chats;
        self.size_topic_list = look.panes.topics;
        self.size_archive_list = look.panes.archive;
        self.size_prompt = look.panes.composer;
        self.prompt_extra_rows = 0;
        if chats == 0 {
            let list = Some(ComponentName::ChatList);
            if self.focus_before_popup == list {
                self.focus_before_popup = Some(ComponentName::Chat);
            }
            if self.component_focused == list {
                self.focus_only(Some(ComponentName::Chat));
            }
        }
    }

    /// Toggle the chat list component.
    pub fn toggle_chat_list(&mut self) {
        self.size_chat_list = if self.size_chat_list == 0 {
            self.app_context
                .look()
                .panes
                .chats
                .min(MAX_SIDE_PANES_SIZE.saturating_sub(self.side_panes_size()))
        } else {
            0
        };
    }
    /// Increase the size of the chat list component.
    pub fn increase_chat_list_size(&mut self) {
        self.resize_side_pane(ComponentName::ChatList, true);
    }

    /// Whether the topic list is drawn: the open chat is a forum and it isn't hidden.
    fn topic_list_shown(&self) -> bool {
        self.size_topic_list > 0 && self.forum_is_open()
    }

    /// Whether the open chat is a forum, or one is being opened.
    fn forum_is_open(&self) -> bool {
        self.app_context.store().open_chat_is_forum()
            || self.app_context.session().sidebar.forum_chat_id.is_some()
    }

    /// Hides or shows the topic list.
    pub fn toggle_topic_list(&mut self) {
        self.size_topic_list = if self.size_topic_list == 0 {
            self.app_context
                .look()
                .panes
                .topics
                .min(MAX_SIDE_PANES_SIZE.saturating_sub(self.side_panes_size()))
        } else {
            0
        };
    }

    /// Shows the archived chats, which start at the open chat again.
    fn show_archive_list(&mut self) {
        if self.archive_list_shown {
            return;
        }
        self.archive_list_shown = true;
        if let Some(archive) = self.components.get_mut(&ComponentName::ArchiveList) {
            archive.update(Action::FocusComponent(ComponentName::ArchiveList));
        }
    }

    /// Hides the archived chats; their focus goes to the chat list.
    fn hide_archive_list(&mut self) {
        self.archive_list_shown = false;
        if self.component_focused == Some(ComponentName::ArchiveList) {
            let next = if self.size_chat_list > 0 {
                ComponentName::ChatList
            } else {
                ComponentName::Chat
            };
            self.focus_only(Some(next));
        }
    }

    /// The side panes shown beside the chat, from the terminal's edge.
    fn side_panes(&self) -> Vec<ComponentName> {
        let shown = |pane: Pane| match pane {
            Pane::Chats => (self.size_chat_list > 0).then_some(ComponentName::ChatList),
            Pane::Archive => self
                .archive_list_shown
                .then_some(ComponentName::ArchiveList),
            Pane::Topics => self.topic_list_shown().then_some(ComponentName::TopicList),
        };
        let order = self.app_context.look().panes.order;
        order.into_iter().filter_map(shown).collect()
    }

    /// The edge the theme has `panel` at.
    fn side(&self, panel: Panel) -> Side {
        self.app_context.look().panels.get(panel).side
    }

    /// Whether the composer is on the screen: one the theme hides is while it has the focus.
    fn composer_shown(&self) -> bool {
        let look = self.app_context.look();
        look.panels.get(Panel::Composer).visible || self.pane() == ComponentName::Prompt
    }

    /// The width a side pane takes, 0 while it isn't shown.
    fn side_pane_width(&self, pane: ComponentName) -> u16 {
        match pane {
            ComponentName::ChatList => self.size_chat_list,
            ComponentName::ArchiveList if self.archive_list_shown => self.size_archive_list,
            ComponentName::TopicList if self.topic_list_shown() => self.size_topic_list,
            _ => 0,
        }
    }

    /// The width the shown side panes take together.
    fn side_panes_size(&self) -> u16 {
        self.side_panes()
            .into_iter()
            .map(|pane| self.side_pane_width(pane))
            .sum()
    }

    fn side_pane_size_mut(&mut self, pane: ComponentName) -> Option<&mut u16> {
        match pane {
            ComponentName::ChatList => Some(&mut self.size_chat_list),
            ComponentName::ArchiveList => Some(&mut self.size_archive_list),
            ComponentName::TopicList => Some(&mut self.size_topic_list),
            _ => None,
        }
    }

    /// Makes a side pane wider (`true`) or narrower, within the chat list's
    /// limits and leaving the chat its share of the width.
    fn resize_side_pane(&mut self, pane: ComponentName, wider: bool) {
        let full = self.side_panes_size() >= MAX_SIDE_PANES_SIZE;
        let Some(size) = self.side_pane_size_mut(pane) else {
            return;
        };
        if wider {
            if *size < MAX_CHAT_LIST_SIZE && !full {
                *size += 1;
            }
        } else if *size > MIN_CHAT_LIST_SIZE {
            *size -= 1;
        }
    }

    /// Narrows the side panes, the leftmost first, until they leave the chat
    /// its share of the width: a forum may open while they are wide.
    fn fit_side_panes(&mut self) {
        for pane in self.side_panes() {
            let excess = self.side_panes_size().saturating_sub(MAX_SIDE_PANES_SIZE);
            if excess == 0 {
                break;
            }
            if let Some(size) = self.side_pane_size_mut(pane) {
                *size -= excess.min(size.saturating_sub(MIN_CHAT_LIST_SIZE));
            }
        }
    }

    /// Increase the size of the chat list component.
    pub fn increase_size_prompt(&mut self) {
        if self.size_prompt == MAX_PROMPT_SIZE {
            return;
        }
        self.size_prompt += 1;
    }
    /// Decrease the size of the chat list component.
    pub fn decrease_chat_list_size(&mut self) {
        self.resize_side_pane(ComponentName::ChatList, false);
    }
    /// Decrease the size of the chat list component.
    pub fn decrease_size_prompt(&mut self) {
        if self.size_prompt == MIN_PROMPT_SIZE {
            return;
        }
        self.size_prompt -= 1;
    }

    /// Panes in the order Left/Right move through; hidden lists are skipped.
    fn panes(&self) -> Vec<ComponentName> {
        let mut panes = self.side_panes();
        let chat = [ComponentName::Chat, ComponentName::Prompt];
        if self.side(Panel::Chats) == Side::Right {
            panes.reverse();
            panes.splice(0..0, chat);
        } else {
            panes.extend(chat);
        }
        panes
    }

    /// Focuses the pane `step` panes away from the focused one, stopping at
    /// the ends. With nothing focused, the chat.
    fn focus_pane(&mut self, step: isize) {
        let panes = self.panes();
        let next = match self
            .component_focused
            .and_then(|focused| panes.iter().position(|pane| *pane == focused))
        {
            Some(index) => index
                .checked_add_signed(step)
                .and_then(|index| panes.get(index))
                .copied(),
            None => Some(ComponentName::Chat),
        };
        if let Some(next) = next {
            self.focus_only(Some(next));
        }
    }

    /// Like concord: Alt+Right makes the focused pane wider, Alt+Left narrower.
    /// The chat and the prompt share the right side, so they grow together,
    /// taking from the pane left of them.
    fn resize_focused_width(&mut self, wider: bool) {
        let side_panes = self.side_panes();
        match self.component_focused {
            Some(ComponentName::Chat | ComponentName::Prompt) => {
                if let Some(left) = side_panes.last() {
                    self.resize_side_pane(*left, !wider);
                }
            }
            Some(pane) if side_panes.contains(&pane) => self.resize_side_pane(pane, wider),
            _ => {}
        }
    }

    /// Alt+Up makes the focused pane taller, Alt+Down shorter: the chat and
    /// the prompt trade rows.
    fn resize_focused_height(&mut self, taller: bool) {
        let prompt_grows = match self.component_focused {
            Some(ComponentName::Prompt) => taller,
            Some(ComponentName::Chat) => !taller,
            _ => return,
        };
        if prompt_grows {
            if self.size_prompt + self.prompt_extra_rows < MAX_PROMPT_SIZE {
                self.prompt_extra_rows += 1;
            }
        } else {
            self.prompt_extra_rows = self.prompt_extra_rows.saturating_sub(1);
        }
    }

    /// The action that tells a popup of the terminal's own it is being hidden.
    fn hide_action(popup: ComponentName) -> Option<Action> {
        Some(match popup {
            ComponentName::CommandGuide => Action::HideCommandGuide,
            ComponentName::FileUploadExplorer => Action::HideFileUploadExplorer,
            ComponentName::LeaderMenu => Action::HideLeaderMenu,
            _ => return None,
        })
    }

    /// The component that draws `name`: one draws every popup of the session but the
    /// sticker picker.
    fn drawn_by(name: ComponentName) -> ComponentName {
        if name.is_session_popup() && name != ComponentName::StickerPicker {
            ComponentName::Picker
        } else {
            name
        }
    }

    /// Hands `action` to the component that draws `name`, focused or not.
    fn tell(&mut self, name: ComponentName, action: Action) {
        if let Some(component) = self.components.get_mut(&Self::drawn_by(name)) {
            component.update(action);
        }
    }

    /// The focused pane, or under a popup, the one focused before it.
    fn pane(&self) -> ComponentName {
        self.component_focused
            .filter(|name| !name.is_popup())
            .or(self.focus_before_popup)
            .unwrap_or_else(|| self.default_pane())
    }

    /// The chat an action is about: the selected one in a chat list, the open one in the
    /// other panes.
    fn acts_on_open_chat(&self) -> Option<i64> {
        match self.app_context.store().open_chat_id_i64() {
            0 => {
                self.status(t!("tui-open-a-chat-first"));
                None
            }
            chat_id => Some(chat_id),
        }
    }

    fn status(&self, message: &str) {
        let _ = self
            .app_context
            .action_tx()
            .send(Action::StatusMessage(message.to_owned()));
    }

    /// Shows the popup the session has open, or closes the one it closed.
    fn sync_popup(&mut self) {
        let open = open_popup(&self.app_context.session());
        let shown = self.active_popup.filter(ComponentName::is_session_popup);
        match open {
            Some(popup) if open != shown => self.show_popup(popup, Action::SessionChanged),
            None if shown.is_some() => {
                self.active_popup = None;
                let refocus = self.focus_before_popup.take();
                self.focus_only(refocus);
            }
            _ => {}
        }
    }

    /// Closes the popup the session has open.
    fn close_session_popup(&mut self, popup: ComponentName) {
        if popup == ComponentName::StickerPicker {
            if self.app_context.session().composer.picker.open {
                self.app_context.act(SessionAction::TogglePicker);
            }
        } else {
            self.tell(popup, Action::Popup(PopupOp::Close));
        }
    }

    /// Opens an edit, then the external editor on its text.
    fn edit_in_editor(&self, message_id: i64) {
        self.app_context
            .act(SessionAction::Message(MessageOp::Edit, message_id));
        if self.app_context.session().composer.editing == Some(message_id) {
            // Once the prompt has the message
            let _ = self.app_context.action_tx().send(Action::PromptOpenEditor);
        }
    }

    fn is_popup_visible(&self, popup: ComponentName) -> bool {
        self.active_popup == Some(popup)
    }

    /// The pane focused when no other one is: the chat list, or the chat
    /// while the chat list is hidden.
    fn default_pane(&self) -> ComponentName {
        if self.size_chat_list > 0 {
            ComponentName::ChatList
        } else {
            ComponentName::Chat
        }
    }

    /// Focuses `name` and unfocuses every other component. Some pane always
    /// has the focus: `None` focuses the [default pane](Self::default_pane).
    fn focus_only(&mut self, name: Option<ComponentName>) {
        let name = Some(name.unwrap_or_else(|| self.default_pane()));
        if self.component_focused != name {
            self.leave_prompt(name);
        }
        self.component_focused = name;
        self.app_context.set_focused_component(name);
        let focused = name.map(Self::drawn_by);
        for (component_name, component) in self.components.iter_mut() {
            if Some(*component_name) == focused {
                component.focus();
            } else {
                component.unfocus();
            }
        }
    }

    /// Going from the prompt to another pane, not to a popup over it, keeps what was
    /// written as the chat's draft and gives up an edit.
    fn leave_prompt(&self, to: Option<ComponentName>) {
        let from_prompt = self.component_focused == Some(ComponentName::Prompt)
            || (self.component_focused.is_some_and(|c| c.is_popup())
                && self.focus_before_popup == Some(ComponentName::Prompt));
        let to_pane = to.is_some_and(|c| !c.is_popup() && c != ComponentName::Prompt);
        if from_prompt && to_pane {
            if self.app_context.session().composer.editing.is_some() {
                self.app_context.act(SessionAction::CancelReplyEdit);
            }
            self.app_context.act(SessionAction::SaveDraft);
        }
    }

    /// Hides `popup` if it is visible, without moving the focus.
    fn hide_popup(&mut self, popup: ComponentName) {
        if !self.is_popup_visible(popup) {
            return;
        }
        if popup.is_session_popup() {
            self.close_session_popup(popup);
        }
        self.active_popup = None;
        if let Some(component) = self.components.get_mut(&Self::drawn_by(popup)) {
            if let Some(action) = Self::hide_action(popup) {
                component.update(action);
            }
            component.unfocus();
        }
    }

    /// Shows `popup` on top of the window and focuses it, so its keymap is active.
    fn show_popup(&mut self, popup: ComponentName, action: Action) {
        if let Some(active) = self.active_popup
            && active != popup
        {
            // The session shows one at a time: it closed the other one itself
            if popup.is_session_popup() && active.is_session_popup() {
                self.active_popup = None;
            } else {
                self.hide_popup(active);
            }
        }
        if let Some(pane) = self.component_focused.filter(|c| !c.is_popup()) {
            self.focus_before_popup = Some(pane);
        }
        self.active_popup = Some(popup);
        self.focus_only(Some(popup));
        self.tell(popup, action);
    }

    /// Hides `popup` and, when it had the focus, gives it back to the pane it was opened from.
    fn close_popup(&mut self, popup: ComponentName) {
        let had_focus = self.component_focused == Some(popup);
        self.hide_popup(popup);
        if had_focus {
            let refocus = self.focus_before_popup.take();
            self.focus_only(refocus);
        }
    }

    /// Shows `popup`, or closes it when it is already visible.
    fn toggle_popup(&mut self, popup: ComponentName, action: Action) {
        if self.is_popup_visible(popup) {
            self.close_popup(popup);
        } else {
            self.show_popup(popup, action);
        }
    }

    /// Draws the screen `name` in `area`; every screen is made in [`CoreWindow::new`].
    fn draw_child(
        &mut self,
        name: ComponentName,
        frame: &mut ratatui::Frame<'_>,
        area: Rect,
    ) -> io::Result<()> {
        self.components
            .get_mut(&Self::drawn_by(name))
            .unwrap_or_else(|| panic!("Failed to get component: {name}"))
            .draw(frame, area)
    }
}
/// Implement the `HandleFocus` trait for the `CoreWindow` struct.
/// This trait allows the `CoreWindow` to be focused or unfocused.
impl HandleFocus for CoreWindow {
    /// Set the `focused` flag for the `CoreWindow`.
    fn focus(&mut self) {
        self.focused = true;
    }
    /// Set the `focused` flag for the `CoreWindow`.
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Implement the `Component` trait for the `ChatListWindow` struct.
impl Component for CoreWindow {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> std::io::Result<()> {
        self.action_tx = Some(tx.clone());
        for component in self.components.values_mut() {
            component.register_action_handler(tx.clone())?;
        }
        Ok(())
    }

    fn handle_events(&mut self, event: Option<Event>) -> Result<Option<Action>, AppError> {
        let Some(ev) = event else {
            return Ok(None);
        };
        // Forward mouse events to the active popup before checking the panes below it.
        if let Event::Mouse(mouse) = ev {
            // Popups own mouse clicks while visible. Let them handle clicks inside
            // their bounds and dismiss themselves for clicks outside; otherwise
            // the normal pane focus logic would close them on every click.
            if let Some(popup) = self.active_popup
                && let Some(component) = self.components.get_mut(&Self::drawn_by(popup))
            {
                return component.handle_mouse_events(mouse).map_err(AppError::from);
            }
            // Left click: focus the section under the cursor (chat list, chat
            // window, prompt), and the same click acts in it, e.g. opens a chat
            if let MouseEventKind::Down(MouseButton::Left) = mouse.kind {
                let col = mouse.column;
                let row = mouse.row;
                for name in [
                    ComponentName::ChatList,
                    ComponentName::ArchiveList,
                    ComponentName::TopicList,
                    ComponentName::Chat,
                    ComponentName::Prompt,
                ] {
                    if let Some(rect) = self.last_focusable_areas.get(&name) {
                        let in_rect = col >= rect.x
                            && col < rect.x + rect.width
                            && row >= rect.y
                            && row < rect.y + rect.height;
                        if in_rect && self.component_focused != Some(name) {
                            self.update(Action::FocusComponent(name));
                            break;
                        }
                    }
                }
            }
            if let Some(name) = self.component_focused
                && let Some(component) = self.components.get_mut(&name)
            {
                return component.handle_mouse_events(mouse).map_err(AppError::from);
            }
            return Ok(None);
        }
        let binding = self.app_context.keymap_config();
        let map = binding.get_map_of(self.component_focused);
        if let Some(action_binding) = map.get(&ev) {
            match action_binding {
                ActionBinding::Single { action, .. } => {
                    return Ok(Some(action.clone()));
                }
                ActionBinding::Multiple(_map_event_action) => {
                    tracing::warn!(
                        "Multiple action bindings are not supported yet. They are supported only for default key bindings because there are not the app context to handle them here."
                    );
                    todo!();
                }
            }
        }
        Ok(Some(Action::Unknown))
    }

    fn update(&mut self, action: Action) {
        match action {
            // The topic list is only there for a forum; focusing it shows it again
            Action::FocusComponent(ComponentName::TopicList) if !self.forum_is_open() => {}
            Action::FocusComponent(component_name) => {
                if component_name == ComponentName::TopicList && self.size_topic_list == 0 {
                    self.toggle_topic_list();
                }
                if component_name == ComponentName::ChatList && self.size_chat_list == 0 {
                    self.toggle_chat_list();
                }
                if component_name == ComponentName::ArchiveList {
                    self.show_archive_list();
                }
                // Leaving a popup closes it
                if let Some(popup) = self.active_popup
                    && popup != component_name
                {
                    self.hide_popup(popup);
                }
                self.focus_only(Some(component_name));
            }
            // Esc closes a popup or leaves the prompt; a pane keeps the focus
            Action::UnfocusComponent => match self.active_popup {
                Some(popup) if popup.is_session_popup() => self.close_session_popup(popup),
                Some(popup) => self.close_popup(popup),
                // Leaving the prompt goes back to the messages, like concord
                None if self.component_focused == Some(ComponentName::Prompt) => {
                    if self.app_context.session().composer.inline_query.is_some() {
                        // The bot's answers over it first
                        self.app_context.act(SessionAction::CloseInlineResults);
                        return;
                    }
                    self.app_context.act(SessionAction::CancelReplyEdit);
                    self.focus_only(Some(ComponentName::Chat));
                }
                // Marked messages first
                None if !self.app_context.session().timeline.selected.is_empty() => {
                    self.tell(ComponentName::Chat, Action::ChatWindowUnselect);
                }
                None => {}
            },
            Action::SessionChanged => {
                self.sync_popup();
                for component in self.components.values_mut() {
                    component.update(Action::SessionChanged);
                }
            }
            // An open popup keeps the focus: the pane has it once it closes
            Action::Restyle(_) => self.follow_look(),
            Action::FocusUnderPopup(pane) => {
                if self.active_popup.is_some() {
                    self.focus_before_popup = Some(pane);
                } else {
                    self.update(Action::FocusComponent(pane));
                }
            }
            Action::SetInput(input, _) => {
                let name = match input {
                    Input::Composer => ComponentName::Prompt,
                    Input::ChatFilter => ComponentName::ChatList,
                    Input::Overlay => ComponentName::Picker,
                    // Signing in is over before the TUI starts
                    Input::Auth | Input::AuthSecondary => return,
                };
                self.tell(name, action);
            }
            Action::Scroll(_) => self.tell(ComponentName::Chat, action),
            Action::FocusNextPane => self.focus_pane(1),
            Action::FocusPreviousPane => self.focus_pane(-1),
            Action::ResizePaneWider => self.resize_focused_width(true),
            Action::ResizePaneNarrower => self.resize_focused_width(false),
            Action::ResizePaneTaller => self.resize_focused_height(true),
            Action::ResizePaneShorter => self.resize_focused_height(false),
            Action::ToggleChatList => {
                self.toggle_chat_list();
                // A hidden chat list can't keep the focus
                if self.size_chat_list == 0
                    && self.component_focused == Some(ComponentName::ChatList)
                {
                    self.focus_only(Some(ComponentName::Chat));
                }
            }
            Action::ToggleArchiveList => {
                if self.archive_list_shown {
                    self.hide_archive_list();
                } else {
                    self.show_archive_list();
                }
            }
            Action::CloseArchiveList => self.hide_archive_list(),
            Action::ToggleTopicList => {
                self.toggle_topic_list();
                // A hidden topic list can't keep the focus
                if self.size_topic_list == 0
                    && self.component_focused == Some(ComponentName::TopicList)
                {
                    self.focus_only(Some(ComponentName::Chat));
                }
            }
            Action::IncreaseChatListSize => {
                self.increase_chat_list_size();
            }
            Action::DecreaseChatListSize => {
                self.decrease_chat_list_size();
            }
            Action::IncreasePromptSize => {
                self.increase_size_prompt();
            }
            Action::DecreasePromptSize => {
                self.decrease_size_prompt();
            }
            Action::TryQuit => {
                if self.component_focused != Some(ComponentName::Prompt) {
                    self.action_tx
                        .as_ref()
                        .unwrap_or_else(|| panic!("Failed to get action_tx on CoreWindow"))
                        .send(Action::Quit)
                        .unwrap_or_else(|_| panic!("Failed to send action Quit from CoreWindow"));
                }
            }
            Action::ShowCommandGuide => self.toggle_popup(ComponentName::CommandGuide, action),
            Action::HideCommandGuide => self.close_popup(ComponentName::CommandGuide),
            Action::ShowLeaderMenu => self.show_popup(ComponentName::LeaderMenu, action),
            Action::HideLeaderMenu => self.close_popup(ComponentName::LeaderMenu),
            // The chat lists act on their selected chat, other panes on the open one
            Action::ShowChatActions
            | Action::SelectedChat(_)
            | Action::ShowProfile
            | Action::MovePinnedChat(_) => {
                let pane = self.pane();
                if matches!(pane, ComponentName::ChatList | ComponentName::ArchiveList) {
                    self.tell(pane, action);
                } else if let Some(chat_id) = self.acts_on_open_chat() {
                    act_on_chat(&self.app_context, chat_id, &action);
                }
            }
            Action::ShowMyProfile | Action::ShowEditProfile => {
                let me = self.app_context.store().me();
                let others = matches!(
                    self.app_context.session().overlay,
                    Overlay::Profile { chat_id, .. } if chat_id != me
                );
                if me == 0 {
                    self.status(t!("tui-own-profile-unknown"));
                } else if action == Action::ShowMyProfile {
                    // Your user ID is also the ID of your chat with yourself
                    self.app_context.act(SessionAction::Open(Open::Profile(me)));
                } else if others {
                    self.status(t!("tui-not-own-profile"));
                } else {
                    self.app_context.act(SessionAction::Open(Open::EditProfile));
                }
            }
            Action::ShowNotificationSettings => {
                let open = self.app_context.store().open_chat_id_i64();
                let chat = (open != 0).then_some(open);
                self.app_context
                    .act(SessionAction::Open(Open::NotificationSettings(chat)));
            }
            Action::ShowStickerPicker => {
                if self.app_context.store().open_chat_id().is_none() {
                    self.status(t!("tui-sticker-no-chat"));
                } else if !self.app_context.session().composer.picker.open {
                    self.app_context.act(SessionAction::TogglePicker);
                }
            }
            Action::EditInEditor(message_id) => self.edit_in_editor(message_id),
            Action::Popup(PopupOp::Close)
                if self.active_popup == Some(ComponentName::StickerPicker) =>
            {
                self.close_session_popup(ComponentName::StickerPicker);
            }
            // The files weren't sent: what named them comes back in the prompt
            Action::FilesNotSent => {
                self.tell(ComponentName::Prompt, action);
                self.app_context.act(SessionAction::CloseOverlay);
            }
            #[cfg(feature = "media-preview")]
            Action::PreviewDecoded(_) => {
                // Each keeps only the previews it asked for
                for name in [ComponentName::Chat, ComponentName::StickerPicker] {
                    if let Some(component) = self.components.get_mut(&name) {
                        component.update(action.clone());
                    }
                }
            }
            Action::ShowFileUploadExplorer => {
                self.toggle_popup(ComponentName::FileUploadExplorer, action);
            }
            Action::HideFileUploadExplorer => self.close_popup(ComponentName::FileUploadExplorer),
            Action::ChatListSearch => {
                // Not while writing, where its key may be typed
                if self.component_focused != Some(ComponentName::Prompt) {
                    self.update(Action::FocusComponent(ComponentName::ChatList));
                    self.tell(ComponentName::ChatList, action);
                }
            }
            Action::ChatListRestoreSort => self.tell(ComponentName::ChatList, action),
            // Whatever is focused: they are about what is written
            Action::PromptOpenEditor | Action::EditorClosed(_) => {
                self.tell(ComponentName::Prompt, action);
            }
            _ => {
                if let Some(focused) = self.component_focused {
                    self.tell(focused, action);
                }
            }
        }
    }

    fn draw(&mut self, frame: &mut ratatui::Frame<'_>, area: Rect) -> io::Result<()> {
        self.fit_side_panes();
        let vm = view_model::build(self);
        let areas = view::layout(area, &vm);
        // For click-to-focus
        for (pane, pane_area) in [
            (ComponentName::ChatList, areas.chat_list),
            (ComponentName::ArchiveList, areas.archive_list),
            (ComponentName::TopicList, areas.topic_list),
            (ComponentName::Chat, areas.chat),
            (ComponentName::Prompt, areas.prompt),
        ] {
            self.last_focusable_areas.insert(pane, pane_area);
        }
        self.draw_child(ComponentName::ChatList, frame, areas.chat_list)?;
        if areas.archive_list.width > 0 {
            self.draw_child(ComponentName::ArchiveList, frame, areas.archive_list)?;
        }
        if areas.topic_list.width > 0 {
            self.draw_child(ComponentName::TopicList, frame, areas.topic_list)?;
        }
        self.draw_child(ComponentName::Chat, frame, areas.chat)?;
        if vm.reply_rows.is_some() {
            self.draw_child(ComponentName::ReplyMessage, frame, areas.reply)?;
        }
        if vm.prompt_rows > 0 {
            self.draw_child(ComponentName::Prompt, frame, areas.prompt)?;
        }
        // The popup over everything
        if let Some(popup) = self.active_popup {
            self.draw_child(popup, frame, area)?;
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
