//! Small labels: counts, dates.

use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Role, Sense, StrokeKind, Ui, Vec2,
    WidgetInfo, vec2,
};

use super::label::bold_font;
use crate::tokens::{Control, NightPalette as P, Size, Typeface};

fn pill(
    ui: &mut Ui,
    label: impl Into<String>,
    font: FontId,
    (bg, fg): (Color32, Color32),
    margin: Vec2,
) -> Response {
    let label = label.into();
    let galley = ui.painter().layout_no_wrap(label.clone(), font, fg);
    let (rect, response) = ui.allocate_exact_size(galley.size() + margin * 2.0, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &label));
    ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, fg);
    response
}

/// A count or a sign in a colored pill.
pub fn badge(ui: &mut Ui, label: impl Into<String>, bg: Color32, fg: Color32) -> Response {
    pill(ui, label, Typeface::badge(), (bg, fg), vec2(6.0, 1.0))
}

/// Paints a count or a sign in a pill whose `align` corner or side is at `at`; its area.
pub fn paint_badge(
    ui: &Ui,
    align: Align2,
    at: Pos2,
    label: &str,
    colors: (Color32, Color32),
) -> Rect {
    let style = Control::Badge.style();
    let (bg, fg) = colors;
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), Typeface::badge(), fg);
    let mut size = galley.size() + 2.0 * style.padding.unwrap_or(vec2(5.5, 1.0));
    size.x = size.x.max(18.0);
    let rect = align.anchor_size(at, size);
    let radius = style.radius.unwrap_or(9.0);
    ui.painter()
        .rect(rect, radius, bg, style.stroke(), StrokeKind::Inside);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, fg);
    rect
}

/// The colors behind and of a count of unread messages: blue, gray when muted, inverted on
/// the open chat's row.
pub fn unread_colors(selected: bool, muted: bool) -> (Color32, Color32) {
    if selected {
        (P::on_accent(), P::surface_selected())
    } else if muted {
        (P::badge_muted(), P::on_accent())
    } else {
        let style = Control::Badge.style();
        (
            style.background.unwrap_or_else(P::badge_unread),
            style.foreground.unwrap_or_else(P::on_accent),
        )
    }
}

/// A day between messages, or a notice over the chat's background.
pub fn date_pill(ui: &mut Ui, label: impl Into<String>) -> Response {
    let colors = (P::date_pill(), P::text_primary());
    pill(ui, label, bold_font(Size::small()), colors, vec2(12.0, 3.0))
}
