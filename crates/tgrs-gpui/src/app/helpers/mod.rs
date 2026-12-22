//! Small GPUI building blocks shared by the screens.

use gpui::{App, ElementId, Rgba, SharedString, Svg, Window, div, prelude::*, px, svg};
use tgrs_app::assets::Icon;
use tgrs_gpui_ui::tokens::NightPalette;

/// A round icon button.
pub(crate) fn icon_btn(
    id: &'static str,
    icon: Icon,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(34.))
        .rounded_full()
        .when(active, |d| d.bg(NightPalette::surface_elevated()))
        .hover(|s| s.bg(NightPalette::surface_elevated()))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .on_click(on_click)
        .child(icon_view(
            icon,
            20.,
            if active {
                NightPalette::accent_text()
            } else {
                NightPalette::text_secondary()
            },
        ))
}

/// An entry of a context menu.
pub(crate) fn ctx_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    danger: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(14.))
        .py(px(7.))
        .hover(|s| s.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .text_sm()
        .text_color(if danger {
            NightPalette::danger()
        } else {
            NightPalette::text_primary()
        })
        .on_click(on_click)
        .child(label.into())
}

/// `icon` in `color`.
pub(crate) fn icon_view(icon: Icon, size_px: f32, color: Rgba) -> Svg {
    svg()
        .path(icon.path())
        .size(px(size_px))
        .flex_shrink_0()
        .text_color(color)
}

/// A two-line row of the drawer; `clickable` adds the hover and the pointer.
pub(crate) fn drawer_row(
    id: impl Into<ElementId>,
    icon: Option<Icon>,
    primary: impl Into<SharedString>,
    secondary: impl Into<SharedString>,
    clickable: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let s: SharedString = secondary.into();
    div()
        .id(id)
        .px(px(12.))
        .py(px(9.))
        .rounded(px(8.))
        .when(clickable, |d| {
            d.hover(|st| st.bg(NightPalette::surface_hover()))
                .cursor_pointer()
        })
        .flex()
        .flex_col()
        .gap(px(2.))
        .on_click(on_click)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_sm()
                .text_color(NightPalette::text_primary())
                .children(icon.map(|i| icon_view(i, 16., NightPalette::text_secondary())))
                .child(primary.into()),
        )
        .when(!s.is_empty(), |d| {
            d.child(
                div()
                    .text_xs()
                    .text_color(NightPalette::text_secondary())
                    .child(s),
            )
        })
}
