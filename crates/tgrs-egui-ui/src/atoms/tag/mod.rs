//! Small labels: counts, dates.

use egui::{Color32, CornerRadius, FontId, Response, Role, Sense, Ui, Vec2, WidgetInfo, vec2};

use super::label::bold_font;
use crate::tokens::{NightPalette as P, Size, Typeface};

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

/// The colors behind and of a count of unread messages: blue, gray when muted, inverted on
/// the open chat's row.
pub fn unread_colors(selected: bool, muted: bool) -> (Color32, Color32) {
    if selected {
        (P::on_accent(), P::surface_selected())
    } else if muted {
        (P::badge_muted(), P::on_accent())
    } else {
        (P::badge_unread(), P::on_accent())
    }
}

/// A day between messages, or a notice over the chat's background.
pub fn date_pill(ui: &mut Ui, label: impl Into<String>) -> Response {
    let colors = (P::date_pill(), P::text_primary());
    pill(ui, label, bold_font(Size::small()), colors, vec2(12.0, 3.0))
}
