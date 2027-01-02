//! A picture in whose place others come by themselves, such as a sticker or a GIF.

use xilem::{
    ImageBrush, ViewCtx,
    core::{MessageCtx, MessageProxy, ViewPathTracker},
    masonry::core::{Widget, WidgetMut},
    tokio::{sync::watch, task::JoinHandle},
};

#[cfg(test)]
mod tests;

/// What is seen in the place of a picture.
#[derive(Debug, Clone)]
pub struct Shown {
    still: Option<ImageBrush>,
    /// Those that come in its place, one after the other.
    frames: Option<watch::Receiver<Option<ImageBrush>>>,
}

impl From<ImageBrush> for Shown {
    fn from(still: ImageBrush) -> Self {
        Self {
            still: Some(still),
            frames: None,
        }
    }
}

impl PartialEq for Shown {
    fn eq(&self, other: &Self) -> bool {
        let is_same = match (&self.frames, &other.frames) {
            (Some(frames), Some(others)) => frames.same_channel(others),
            (None, None) => true,
            _ => false,
        };
        is_same && self.still == other.still
    }
}

impl Shown {
    /// The `still` picture until there are `frames`; nothing if there is neither yet.
    pub fn new(
        still: Option<ImageBrush>,
        frames: Option<watch::Receiver<Option<ImageBrush>>>,
    ) -> Option<Self> {
        let shown = Self { still, frames };
        shown.now().is_some().then_some(shown)
    }

    /// Like [`Self::new`], but keeps waiting for the first frame even when `still` is `None`.
    pub fn pending(
        still: Option<ImageBrush>,
        frames: Option<watch::Receiver<Option<ImageBrush>>>,
    ) -> Option<Self> {
        (still.is_some() || frames.is_some()).then_some(Self { still, frames })
    }

    /// What is seen at this moment.
    pub(crate) fn now(&self) -> Option<ImageBrush> {
        let frame = self
            .frames
            .as_ref()
            .and_then(|frames| frames.borrow().clone());
        frame.or_else(|| self.still.clone())
    }
}

/// There is another one.
#[derive(Debug)]
struct Next;

/// Draws a widget anew at each frame, until it is dropped.
#[doc(hidden)]
#[derive(Default)]
pub struct Follows(Option<JoinHandle<()>>);

impl Drop for Follows {
    fn drop(&mut self) {
        if let Some(task) = &self.0 {
            task.abort();
        }
    }
}

impl Follows {
    /// Tells the view that is built now of each frame of `shown`.
    pub(crate) fn new(shown: Option<&Shown>, ctx: &mut ViewCtx) -> Self {
        let frames = shown.and_then(|shown| shown.frames.clone());
        Self(frames.map(|mut frames| {
            let proxy = MessageProxy::new(ctx.proxy(), ctx.view_path().into());
            // Of the one that is there now it knows, for it is about to be drawn
            frames.mark_unchanged();
            ctx.runtime().spawn(async move {
                while frames.changed().await.is_ok() && proxy.message(Next).is_ok() {}
            })
        }))
    }

    /// Draws `element` if this is what `message` is about.
    pub(crate) fn hears<W: Widget>(
        message: &mut MessageCtx,
        element: &mut WidgetMut<'_, W>,
    ) -> bool {
        let is_next = message.take_message::<Next>().is_some();
        if is_next {
            element.ctx.request_paint_only();
        }
        is_next
    }
}
