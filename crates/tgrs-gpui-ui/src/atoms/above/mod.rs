//! Something over what comes after it.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

/// `child` where it would be anyway, but over everything that isn't in one of these, and the
/// first to hear the mouse. Unlike with [`gpui::deferred`], what cuts off the things around it
/// cuts it off, too.
pub fn above(child: impl IntoElement) -> Above {
    Above {
        child: Some(child.into_any_element()),
    }
}

/// What [`above`] makes.
pub struct Above {
    /// Nothing once it is to be drawn.
    child: Option<AnyElement>,
}

impl Element for Above {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = self.child.as_mut();
        let child = child.map(|child| child.request_layout(window, cx));
        let layout = child.unwrap_or_else(|| window.request_layout(Default::default(), [], cx));
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        if let Some(child) = self.child.take() {
            let (offset, mask) = (window.element_offset(), window.content_mask());
            window.defer_draw(child, offset, 0, Some(mask));
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}
