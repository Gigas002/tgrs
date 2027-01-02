//! Something that is scrolled where it is higher than its space.

use xilem::{
    AnyWidgetView, WidgetView,
    masonry::{
        core::DefaultProperties,
        properties::{AutoHideScrollBar, Collapsible},
        widgets::{Passthrough, Portal, ScrollBar},
    },
    view::{self, portal},
};

/// `view`, as wide as its space. The bar beside it is there only while the pointer moves over it.
pub fn scrolled<State: 'static>(
    view: impl WidgetView<State>,
) -> view::Portal<Box<AnyWidgetView<State>>, State, ()> {
    portal(view.boxed()).constrain_horizontal(true)
}

/// What hides the bars: their colors are Masonry's own, whatever the theme.
pub(crate) fn hide_bars(properties: &mut DefaultProperties) {
    properties.insert::<Portal<Passthrough>, _>(AutoHideScrollBar(true));
    properties.insert::<ScrollBar, _>(Collapsible(true));
}
