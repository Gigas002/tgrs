//! Xilem's driver, which can also be asked to look at the window: only what Masonry hands to
//! a driver knows that.

use masonry_winit::app::{AppDriver, DriverCtx, MasonryState, WgpuContext, WindowId};
use tokio::sync::mpsc::UnboundedSender;
use xilem::masonry::core::{ErasedAction, TextEvent, WidgetId};

use crate::state::{KeyPress, WindowLook};

/// Asks a [`Driver`] to look at its window, and to tell the app if that is another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    /// At all of it.
    Whole,
    /// Only at who draws its frame, which is known without asking the desktop.
    Frame,
}

/// See the module.
pub(super) struct Driver {
    inner: Box<dyn AppDriver>,
    /// How the window was the last time.
    was: WindowLook,
    /// Where the app hears of it.
    tell: UnboundedSender<KeyPress>,
}

impl Driver {
    pub(super) fn new(inner: Box<dyn AppDriver>, tell: UnboundedSender<KeyPress>) -> Self {
        Self {
            inner,
            was: WindowLook::default(),
            tell,
        }
    }

    fn look(&mut self, at: Look, window: &xilem::winit::window::Window) {
        let is = match at {
            Look::Whole => WindowLook {
                active: window.has_focus(),
                maximized: window.is_maximized(),
                full_screen: window.fullscreen().is_some(),
                decorated: window.is_decorated(),
            },
            Look::Frame => WindowLook {
                decorated: window.is_decorated(),
                ..self.was
            },
        };
        if is != self.was {
            self.was = is;
            let _ = self.tell.send(KeyPress::Window(is));
        }
    }
}

impl AppDriver for Driver {
    fn on_action(
        &mut self,
        window: WindowId,
        ctx: &mut DriverCtx<'_>,
        widget: WidgetId,
        action: ErasedAction,
    ) {
        self.inner.on_action(window, ctx, widget, action);
    }

    fn on_async_action(&mut self, window: WindowId, ctx: &mut DriverCtx<'_>, action: ErasedAction) {
        match action.downcast::<Look>() {
            Ok(at) => self.look(*at, ctx.window(window).handle()),
            Err(action) => self.inner.on_async_action(window, ctx, action),
        }
    }

    fn on_root_text_event(&mut self, window: WindowId, ctx: &mut DriverCtx<'_>, event: TextEvent) {
        self.inner.on_root_text_event(window, ctx, event);
    }

    fn on_start(&mut self, state: &mut MasonryState) {
        self.inner.on_start(state);
    }

    fn on_close_requested(&mut self, window: WindowId, ctx: &mut DriverCtx<'_>) {
        self.inner.on_close_requested(window, ctx);
    }

    fn on_wgpu_ready(&mut self, wgpu: &WgpuContext<'_>) {
        self.inner.on_wgpu_ready(wgpu);
    }
}
