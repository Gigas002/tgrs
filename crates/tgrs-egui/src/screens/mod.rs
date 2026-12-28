//! The screens, each drawing one view model of the session.

mod auth;
mod buttons;
mod chat;
mod composer;
mod context_menu;
mod overlays;
mod sidebar;

use egui::{Color32, Panel, RichText};
use tgrs_app::theme::panels::Side;
use tgrs_egui_ui::{
    atoms::label::styled,
    tokens::{NightPalette as P, Typeface},
};

/// A panel's title, and under it the subtitle in `color` unless it is empty.
fn title_lines(
    title: String,
    subtitle: impl Into<String>,
    color: Color32,
) -> impl Iterator<Item = RichText> {
    let title = styled(title, Typeface::panel_title(), P::text_primary());
    let subtitle = Some(subtitle.into()).filter(|subtitle| !subtitle.is_empty());
    let subtitle = subtitle.map(|words| styled(words, Typeface::panel_subtitle(), color));
    std::iter::once(title).chain(subtitle)
}

/// A panel at `side` of what is left of the space.
pub(crate) fn panel_at(side: Side, id: &str) -> Panel {
    let panel = match side {
        Side::Left => Panel::left(id),
        Side::Right => Panel::right(id),
        Side::Top => Panel::top(id),
        Side::Bottom => Panel::bottom(id),
    };
    panel.resizable(false)
}
