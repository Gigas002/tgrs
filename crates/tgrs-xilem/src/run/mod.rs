//! The event loop: Xilem's own, with the keyboard shortcuts taken out of it first. Masonry
//! gives a key press to the widget with the focus only, and a text box would write the
//! letter of `Ctrl+F`. Files dropped on the window are taken here too (winit tells of them
//! on X11 only).

mod driver;

use std::sync::{Arc, atomic::Ordering, mpsc::Receiver};

use masonry_winit::app::{MasonryState, MasonryUserEvent, WindowId as MasonryWindowId};
use tgrs_app::session::{
    Action,
    shortcuts::{ComposerKey, also_for_text, chord, composer_key, question_key, shortcut},
};
use tokio::sync::mpsc::UnboundedSender;
use xilem::{
    AppState, Blob, EventLoop, WindowView, Xilem,
    masonry::{core::DefaultProperties, parley::FontContext},
    winit::{
        application::ApplicationHandler,
        error::EventLoopError,
        event::{ElementState, KeyEvent, StartCause, WindowEvent},
        event_loop::{ActiveEventLoop, ControlFlow},
        keyboard::{Key, ModifiersState, NamedKey},
        window::WindowId,
    },
};

use self::driver::{Driver, Look};
use crate::{
    emoji::Renderer,
    state::{KeyPress, KeysFor, Seen},
};

/// Runs `app` until its `window` closes, with text in the last `fonts` it got, sending what the
/// shortcuts pressed do to `shortcuts`.
pub fn run<State, Logic, Windows>(
    app: Xilem<State, Logic>,
    window: MasonryWindowId,
    default_properties: DefaultProperties,
    fonts: Receiver<FontContext>,
    (keys, seen): (Arc<KeysFor>, Arc<Seen>),
    shortcuts: UnboundedSender<KeyPress>,
) -> Result<(), EventLoopError>
where
    State: AppState + 'static,
    Logic: FnMut(&mut State) -> Windows + 'static,
    Windows: Iterator<Item = WindowView<State>> + 'static,
{
    let event_loop = EventLoop::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let (driver, windows) =
        app.into_driver_and_windows(move |event| proxy.send_event(event).map_err(|e| e.0));
    let mut main = Main {
        masonry: MasonryState::new::<Renderer>(
            event_loop.create_proxy(),
            event_loop.owned_display_handle(),
            windows,
            default_properties,
        ),
        driver: Driver::new(Box::new(driver), shortcuts.clone()),
        window,
        fonts,
        modifiers: ModifiersState::empty(),
        keys,
        held: None,
        seen,
        shortcuts,
        dropped: Vec::new(),
    };
    event_loop.run_app(&mut main)
}

/// What the event loop calls.
struct Main {
    masonry: MasonryState,
    driver: Driver,
    window: MasonryWindowId,
    /// The fonts to draw text with from now on.
    fonts: Receiver<FontContext>,
    modifiers: ModifiersState,
    /// What the keys are for besides the widget with the focus.
    keys: Arc<KeysFor>,
    /// The key that a question took, until it is up again.
    held: Option<Key>,
    /// What the app looks at of the window.
    seen: Arc<Seen>,
    shortcuts: UnboundedSender<KeyPress>,
    /// Files dropped, which come one by one.
    dropped: Vec<String>,
}

impl Main {
    /// Draws all text with the last fonts sent, once there is a window.
    fn take_fonts(&mut self) {
        // Masonry starts with every font of the system, and has no option for others
        if let Some(root) = self.masonry.roots().next()
            && let Some(fonts) = self.fonts.try_iter().last()
        {
            root.edit_main_subwindow(|mut widget| *widget.ctx.text_contexts().0 = fonts);
            // It adds nothing, but lays all text out again
            root.register_fonts(Blob::new(Arc::new([])));
        }
    }

    /// Runs the shortcut `event` is, if any; whether Masonry shouldn't see it.
    fn take_shortcut(&mut self, event: &KeyEvent) -> bool {
        // A button is pressed when the key is up, and one can have the focus then
        if event.state == ElementState::Released
            && self
                .held
                .take_if(|held| *held == event.logical_key)
                .is_some()
        {
            return true;
        }
        if self.keys.question.load(Ordering::Relaxed) {
            if event.state == ElementState::Pressed {
                self.held = Some(event.logical_key.clone());
                let does = question_press(self.modifiers, &event.logical_key);
                if let Some(action) = does.filter(|_| !event.repeat) {
                    let _ = self.shortcuts.send(KeyPress::Shortcut(action));
                }
            }
            return true;
        }
        if self.modifiers.control_key()
            && !self.modifiers.alt_key()
            && !self.modifiers.shift_key()
            && event.logical_key == Key::Named(NamedKey::Enter)
        {
            if event.state == ElementState::Pressed {
                let _ = self.shortcuts.send(KeyPress::CtrlEnter);
            }
            return true;
        }
        let Some(chord) = pressed(self.modifiers, &event.logical_key) else {
            return false;
        };
        let chooses =
            suggestion_key(&chord).filter(|_| self.keys.suggestions.load(Ordering::Relaxed));
        if let Some(action) = chooses {
            if event.state == ElementState::Pressed {
                let _ = self.shortcuts.send(KeyPress::Shortcut(action));
            }
            return true;
        }
        if chord == "ctrl-k" {
            if event.state == ElementState::Pressed {
                let _ = self.shortcuts.send(KeyPress::CtrlK);
            }
            return true;
        }
        let (press, also_for_text) = match (shortcut(&chord), composer_key(&chord)) {
            (Some(action), _) => (KeyPress::Shortcut(action), also_for_text(&chord)),
            (None, Some(key)) => (
                KeyPress::Composer(key),
                !matches!(key, ComposerKey::Marks(_)),
            ),
            (None, None) => return false,
        };
        if event.state == ElementState::Pressed {
            let _ = self.shortcuts.send(press);
        }
        !also_for_text
    }
}

/// What `chord` does while the composer shows what its text can go on with.
fn suggestion_key(chord: &str) -> Option<Action> {
    Some(match chord {
        "up" => Action::StepAutocomplete(-1),
        "down" => Action::StepAutocomplete(1),
        "tab" => Action::AcceptAutocomplete(None),
        _ => return None,
    })
}

/// What `key` does with the `modifiers` held while something is asked.
fn question_press(modifiers: ModifiersState, key: &Key) -> Option<Action> {
    match key {
        Key::Named(NamedKey::Enter) => question_key("enter"),
        Key::Named(NamedKey::Space) => question_key("space"),
        key => question_key(&pressed(modifiers, key)?),
    }
}

/// The chord of `key` with the `modifiers` held; none for a key no shortcut uses.
fn pressed(modifiers: ModifiersState, key: &Key) -> Option<String> {
    let name = match key {
        Key::Character(text) => text.as_str(),
        Key::Named(NamedKey::Escape) => "escape",
        Key::Named(NamedKey::ArrowUp) => "up",
        Key::Named(NamedKey::ArrowDown) => "down",
        Key::Named(NamedKey::PageUp) => "pageup",
        Key::Named(NamedKey::PageDown) => "pagedown",
        Key::Named(NamedKey::Tab) => "tab",
        Key::Named(NamedKey::Home) => "home",
        Key::Named(NamedKey::End) => "end",
        _ => return None,
    };
    Some(chord(
        modifiers.control_key(),
        modifiers.alt_key(),
        modifiers.shift_key(),
        name,
    ))
}

impl ApplicationHandler<MasonryUserEvent> for Main {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry.handle_resumed(event_loop, &mut self.driver);
        self.take_fonts();
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry.handle_suspended(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::Focused(focused) => self.seen.set_active(*focused),
            WindowEvent::DroppedFile(path) => self.dropped.push(path.display().to_string()),
            WindowEvent::KeyboardInput { event, .. } if self.take_shortcut(event) => return,
            _ => {}
        }
        let look = match &event {
            WindowEvent::Resized(_) | WindowEvent::Focused(_) => Some(Look::Whole),
            WindowEvent::RedrawRequested => Some(Look::Frame),
            _ => None,
        };
        self.masonry
            .handle_window_event(event_loop, id, event, &mut self.driver);
        if let Some(look) = look {
            let look = MasonryUserEvent::AsyncAction(self.window, Box::new(look));
            self.masonry
                .handle_user_event(event_loop, look, &mut self.driver);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: MasonryUserEvent) {
        self.masonry
            .handle_user_event(event_loop, event, &mut self.driver);
        // A theme may have come with it
        self.take_fonts();
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.masonry
            .handle_new_events(event_loop, cause, &mut self.driver);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if !self.dropped.is_empty() {
            let files = Action::DropFiles(std::mem::take(&mut self.dropped));
            let _ = self.shortcuts.send(KeyPress::Shortcut(files));
        }
        if let Some(root) = self.masonry.roots().next() {
            self.seen.set_scale(root.scale_factor());
        }
        self.masonry.handle_about_to_wait(event_loop);
        let wakeup = self.masonry.next_timer_wakeup();
        event_loop.set_control_flow(wakeup.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry.handle_exiting(event_loop);
    }
}

#[cfg(test)]
mod tests;
