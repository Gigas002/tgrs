//! A row of two lines.

use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, px};

use crate::{
    atoms::button::icon,
    tokens::{NightPalette, Size},
};

/// `primary` over `secondary` (left out when empty), after the SVG at `path`; `clickable`
/// adds the hover and the pointer.
pub fn two_line_row(
    id: impl Into<ElementId>,
    path: Option<&'static str>,
    primary: impl Into<SharedString>,
    secondary: impl Into<SharedString>,
    clickable: bool,
) -> Stateful<Div> {
    let secondary = secondary.into();
    div()
        .id(id)
        .px(px(12.))
        .py(px(9.))
        .rounded(Size::radius())
        .when(clickable, |row| {
            row.hover(|st| st.bg(NightPalette::surface_hover()))
                .cursor_pointer()
        })
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(Size::body())
                .text_color(NightPalette::text_primary())
                .children(path.map(|path| icon(path, 16., NightPalette::text_secondary())))
                .child(primary.into()),
        )
        .when(!secondary.is_empty(), |row| {
            row.child(
                div()
                    .text_size(Size::small())
                    .text_color(NightPalette::text_secondary())
                    .child(secondary),
            )
        })
}
