use std::sync::{
    Arc, Mutex, MutexGuard, RwLock,
    atomic::{AtomicBool, AtomicU8, AtomicU16, Ordering},
};

use ratatui::style::Style;
use tgrs_app::{
    bridge::{AuthPrompt, BackendEvent},
    session::{self, Action as SessionAction, Effects, Session, SessionConfig},
};
use tgrs_client::store::Store;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::{
    app::action::Action,
    settings::{
        App, Dirs, HighlightGroup, Keymap, Look, Media, Notifications, Settings, look::Restyled,
    },
    ui::{
        clock::{Clock, SystemClock},
        component_name::ComponentName,
    },
};

/// Generates a getter for the style of a [`HighlightGroup`].
macro_rules! theme_style_generate {
    ($fn_name: ident, $group: ident) => {
        #[doc = concat!("The `", stringify!($group), "` highlight group's style.")]
        #[inline]
        pub fn $fn_name(&self) -> Style {
            self.look
                .read()
                .unwrap()
                .theme
                .style(HighlightGroup::$group)
        }
    };
}

/// The context's clock, as the session reads it.
#[derive(Debug)]
struct SessionClock(Arc<dyn Clock>);

impl session::Clock for SessionClock {
    fn now_unix(&self) -> i64 {
        self.0.now_unix()
    }

    fn now_instant(&self) -> std::time::Instant {
        self.0.now()
    }
}

/// State shared between the run loop and the UI components.
#[derive(Debug)]
pub struct AppContext {
    app: App,
    keymap: Keymap,
    notifications: Notifications,
    media: Media,
    dirs: Dirs,
    /// `theme.toml`, as it was last saved.
    look: RwLock<Arc<Look>>,
    /// Actions from components and background tasks to the run loop.
    action_tx: UnboundedSender<Action>,
    action_rx: Mutex<UnboundedReceiver<Action>>,
    quit: AtomicBool,
    /// When true, the run loop draws once and clears the flag.
    needs_render: AtomicBool,
    store: Arc<Store>,
    /// What is open, selected, written and asked: the state every frontend shares.
    session: Mutex<Session>,
    /// What the session's updates left the run loop to do.
    effects: Mutex<Vec<Effects>>,
    /// The focused component, for context-aware keymap lookup in the run loop.
    /// Encoded as: 0 = None, n = `ComponentName::ALL[n - 1]`.
    focused_component: AtomicU8,
    /// A text input outside the prompt (the chat search) takes typed keys,
    /// so plain characters skip the keymap.
    typing: AtomicBool,
    /// Rows the prompt's text takes, wrapped, beyond the first one.
    prompt_extra_rows: AtomicU16,
    /// This desktop has no file dialog: the built-in file explorer is used.
    pub(super) file_dialog_missing: AtomicBool,
    /// Previews waiting for their file, by its ID.
    #[cfg(feature = "media-preview")]
    pub(super) previews_waiting:
        Mutex<std::collections::HashMap<i32, Vec<super::action::PreviewRequest>>>,
    /// Where the time comes from.
    clock: Arc<dyn Clock>,
}

impl AppContext {
    /// The context for `settings`, over `store`, on the system's clock.
    pub fn new(settings: &Settings, store: Arc<Store>) -> Self {
        Self::with_clock(settings, store, Arc::new(SystemClock))
    }

    /// The context for `settings`, over `store`, reading the time from `clock`.
    pub fn with_clock(settings: &Settings, store: Arc<Store>, clock: Arc<dyn Clock>) -> Self {
        let (action_tx, action_rx) = tokio::sync::mpsc::unbounded_channel::<Action>();
        let config = SessionConfig {
            low_memory: false,
            media: settings.media,
            unread_in_title: settings.notifications.unread_in_title,
            // The chat asks for the ones it draws
            no_pictures: true,
            // The terminal's are as wide as its cells allow
            media_max_width: f32::INFINITY,
            group_gap: settings.look.group_window_secs,
            send_with_ctrl_enter: settings.app.send_with_ctrl_enter,
            ..SessionConfig::default()
        };
        let session_clock = Arc::new(SessionClock(Arc::clone(&clock)));
        let mut session = Session::new(Arc::clone(&store), config, session_clock);
        // The TUI starts once it's signed in
        session.update(SessionAction::Backend(BackendEvent::AuthPrompt(
            AuthPrompt::Ready,
        )));
        Self {
            app: settings.app.clone(),
            keymap: settings.keymap.clone(),
            notifications: settings.notifications.clone(),
            media: settings.media,
            dirs: settings.dirs.clone(),
            look: RwLock::new(Arc::new(settings.look.clone())),
            action_tx,
            action_rx: Mutex::new(action_rx),
            quit: AtomicBool::new(false),
            needs_render: AtomicBool::new(false),
            store,
            session: Mutex::new(session),
            effects: Mutex::default(),
            focused_component: AtomicU8::new(0),
            typing: AtomicBool::new(false),
            prompt_extra_rows: AtomicU16::new(0),
            file_dialog_missing: AtomicBool::new(false),
            #[cfg(feature = "media-preview")]
            previews_waiting: Mutex::default(),
            clock,
        }
    }

    /// Now, from the context's clock.
    pub fn now(&self) -> std::time::Instant {
        self.clock.now()
    }

    /// Today, from the context's clock.
    pub fn today(&self) -> jiff::civil::Date {
        self.clock.today()
    }

    /// `[app]`.
    pub fn app_config(&self) -> &App {
        &self.app
    }

    /// The key bindings.
    pub fn keymap_config(&self) -> &Keymap {
        &self.keymap
    }

    /// `[notifications]`.
    pub fn notifications(&self) -> &Notifications {
        &self.notifications
    }

    /// `[media]`.
    pub fn media(&self) -> Media {
        self.media
    }

    /// The directories files are kept in.
    pub fn dirs(&self) -> &Dirs {
        &self.dirs
    }

    /// Everything `theme.toml` says.
    pub fn look(&self) -> Arc<Look> {
        Arc::clone(&self.look.read().unwrap())
    }

    /// Takes the look of a changed `theme.toml`, if it can be used, and says what became of
    /// it in the status bar.
    pub fn restyle(&self, restyled: &Restyled) {
        let prev_sounds = self.look.read().unwrap().sounds.clone();
        if let Some(look) = &restyled.look {
            *self.look.write().unwrap() = Arc::clone(look);
        }
        self.session().tell_theme(&restyled.change);
        // For the status to be shown, and to update active theme sounds when they changed
        let mut fx = Effects::default();
        if let tgrs_app::theme::watch::Change::Theme(theme, _) = &restyled.change
            && theme.sounds != prev_sounds
        {
            fx.commands
                .push(tgrs_app::bridge::BackendCommand::SetThemeSounds(
                    theme.sounds.clone(),
                ));
        }
        self.effects.lock().unwrap().push(fx);
        self.mark_dirty();
    }

    /// Get the action receiver.
    /// This function takes the lock on the action receiver and returns the action
    /// receiver.
    /// The action receiver is a shared resource and is protected by a mutex.
    ///
    /// # Returns
    /// * `MutexGuard<'_, UnboundedReceiver<Action>>` - The action receiver.
    pub fn action_rx(&self) -> MutexGuard<'_, UnboundedReceiver<Action>> {
        self.action_rx.lock().unwrap()
    }
    /// Sends an action to the run loop.
    pub fn action_tx(&self) -> &UnboundedSender<Action> {
        &self.action_tx
    }
    /// Get the quit flag.
    /// This function returns the value of the quit flag.
    /// The quit flag is a shared resource and is protected by an atomic boolean.
    ///
    /// # Returns
    /// * `bool` - The value of the quit flag.
    pub fn quit_acquire(&self) -> bool {
        self.quit.load(Ordering::Acquire)
    }
    /// Set the quit flag.
    /// This function sets the value of the quit flag.
    /// The quit flag is a shared resource and is protected by an atomic boolean.
    pub fn quit_store(&self, value: bool) {
        self.quit.store(value, Ordering::Release);
    }

    // ----- Render-on-demand (needs_render) -----

    /// Returns whether a render is needed. Used by the main loop to decide
    /// whether to call `terminal.draw()`.
    #[inline]
    pub fn needs_render(&self) -> bool {
        self.needs_render.load(Ordering::Acquire)
    }

    /// Alias for `needs_render()`. Returns true when the UI should be drawn.
    #[inline]
    pub fn should_render(&self) -> bool {
        self.needs_render()
    }

    /// Sets the render-needed flag. Idempotent; safe to call multiple times.
    pub fn set_needs_render(&self, value: bool) {
        self.needs_render.store(value, Ordering::Release);
    }

    /// Marks the UI as dirty so that the next render pass will redraw.
    /// Prefer this over sending `Action::Render` from components.
    #[inline]
    pub fn mark_dirty(&self) {
        self.set_needs_render(true);
    }

    /// Clears the render flag and returns the previous value.
    /// The main loop uses this after drawing so we only draw when dirty.
    #[inline]
    pub fn clear_render_flag(&self) -> bool {
        self.needs_render.swap(false, Ordering::SeqCst)
    }

    /// The Telegram store shared with the client.
    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    /// The shared session, to read. Let go of it before calling [`Self::act`].
    pub fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap()
    }

    /// Does `action` in the shared session. The run loop does the rest: the backend's
    /// commands, the focus, the text boxes ([`Self::take_effects`]).
    pub fn act(&self, action: SessionAction) {
        let effects = self.session().update(action);
        self.effects.lock().unwrap().push(effects);
        self.mark_dirty();
    }

    /// What the session's updates left to do since the last call, in order.
    pub fn take_effects(&self) -> Vec<Effects> {
        std::mem::take(&mut self.effects.lock().unwrap())
    }

    /// Encodes `Option<ComponentName>` to a `u8` for atomic storage.
    #[inline]
    fn encode_component(component: Option<ComponentName>) -> u8 {
        component
            .and_then(|component| ComponentName::ALL.iter().position(|c| *c == component))
            .map_or(0, |index| index as u8 + 1)
    }

    /// Decodes a `u8` to `Option<ComponentName>` from atomic storage.
    #[inline]
    fn decode_component(encoded: u8) -> Option<ComponentName> {
        (encoded as usize)
            .checked_sub(1)
            .and_then(|index| ComponentName::ALL.get(index).copied())
    }

    /// Returns the currently focused UI component for context-aware keymap lookup.
    /// Lock-free read using atomic operations.
    #[inline]
    pub fn focused_component(&self) -> Option<ComponentName> {
        Self::decode_component(self.focused_component.load(Ordering::Acquire))
    }

    /// Sets the currently focused UI component. Called by CoreWindow when focus changes.
    /// Lock-free write using atomic operations.
    #[inline]
    pub fn set_focused_component(&self, component: Option<ComponentName>) {
        self.focused_component
            .store(Self::encode_component(component), Ordering::Release);
    }

    /// Whether the chat list's search is taking typed text.
    pub fn is_typing(&self) -> bool {
        self.typing.load(Ordering::Acquire)
    }

    /// Sets whether the chat list's search takes typed text.
    pub fn set_typing(&self, typing: bool) {
        self.typing.store(typing, Ordering::Release);
    }

    /// Rows the prompt's wrapped text takes beyond the first one, which the
    /// layout makes room for.
    pub fn prompt_extra_rows(&self) -> u16 {
        self.prompt_extra_rows.load(Ordering::Acquire)
    }

    /// Sets [`Self::prompt_extra_rows`]; true when it changed.
    pub fn set_prompt_extra_rows(&self, rows: u16) -> bool {
        self.prompt_extra_rows.swap(rows, Ordering::AcqRel) != rows
    }

    /// The style of `group` in the theme.
    pub fn style(&self, group: HighlightGroup) -> Style {
        self.look.read().unwrap().theme.style(group)
    }

    // Component styles, by the Highlight Group each one uses
    theme_style_generate!(style_border_component_focused, FocusedPaneBorder);
    theme_style_generate!(style_item_selected, SelectedRow);
    theme_style_generate!(style_item_reply_target, ReplyTargetBorder);
    theme_style_generate!(style_timestamp, Timestamp);

    theme_style_generate!(style_chat_list, Normal);
    theme_style_generate!(style_chat_list_item_selected, SelectedRow);
    theme_style_generate!(style_chat_list_item_chat_name, Strong);
    theme_style_generate!(style_chat_list_item_message_content, ChatPreview);
    theme_style_generate!(style_chat_list_item_unread_counter, NotificationBadge);

    theme_style_generate!(style_chat, Normal);
    theme_style_generate!(style_chat_chat_name, PaneTitle);
    theme_style_generate!(style_chat_message_myself_name, SelfMessageAuthor);
    theme_style_generate!(style_chat_message_other_name, MessageAuthor);
    theme_style_generate!(style_chat_message_myself_content, MessageBody);
    theme_style_generate!(style_chat_message_other_content, MessageBody);
    theme_style_generate!(style_chat_message_reply_text, MessageSecondary);
    theme_style_generate!(style_chat_message_myself_reply_name, MessageSecondary);
    theme_style_generate!(style_chat_message_myself_reply_content, MessageSecondary);
    theme_style_generate!(style_chat_message_other_reply_name, MessageSecondary);
    theme_style_generate!(style_chat_message_other_reply_content, MessageSecondary);

    theme_style_generate!(style_prompt, Normal);
    theme_style_generate!(style_prompt_message_text, MessageBody);
    theme_style_generate!(style_prompt_message_text_selected, SelectedRow);
    theme_style_generate!(style_prompt_message_preview_text, Placeholder);

    theme_style_generate!(style_reply_message, ReplyTargetBorder);
    theme_style_generate!(style_reply_message_message_text, MessageSecondary);

    theme_style_generate!(style_status_bar, Normal);
    theme_style_generate!(style_status_bar_size_info_text, HeaderLabel);
    theme_style_generate!(style_status_bar_size_info_numbers, Normal);
    theme_style_generate!(style_status_bar_press_key_text, HeaderLabel);
    theme_style_generate!(style_status_bar_press_key_key, Shortcut);
    theme_style_generate!(style_status_bar_message_quit_text, HeaderLabel);
    theme_style_generate!(style_status_bar_message_quit_key, Shortcut);
    theme_style_generate!(style_status_bar_open_chat_text, HeaderLabel);
    theme_style_generate!(style_status_bar_open_chat_name, HeaderTitle);

    theme_style_generate!(style_title_bar, Normal);
    theme_style_generate!(style_title_bar_title1, HeaderTitle);
    theme_style_generate!(style_title_bar_title2, HeaderTitle);
    theme_style_generate!(style_title_bar_title3, HeaderTitle);
}

#[cfg(test)]
impl AppContext {
    /// A context with default settings and an empty store.
    pub(crate) fn for_tests() -> Arc<Self> {
        Self::for_tests_with_clock(Arc::new(crate::ui::clock::ManualClock::default()))
    }

    /// A context with default settings and an empty store, on `clock`.
    pub(crate) fn for_tests_with_clock(clock: Arc<crate::ui::clock::ManualClock>) -> Arc<Self> {
        Arc::new(Self::with_clock(
            &Settings::for_tests(),
            Arc::new(Store::default()),
            clock,
        ))
    }
}
