//! Buttons.

use egui::{
    Button, Color32, FontId, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};

use super::label::styled;
use crate::{
    icons::{icon, name},
    tokens::{Control, NightPalette as P, Size, Style, Typeface},
};

/// Width and height of the icon in an [`icon_button`].
const ICON: f32 = 20.0;

/// How big an [`icon_button`] is.
pub fn icon_button_size() -> Vec2 {
    let padding = Control::IconButton.style().padding;
    Vec2::splat(ICON) + 2.0 * padding.unwrap_or(Vec2::splat(7.0))
}

/// What a [`text_button`] is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// The main thing to do.
    Primary,
    /// Another thing to do.
    Plain,
    /// Destroys something.
    Danger,
    /// Another thing to do, without a background.
    Quiet,
}

/// A round button with the SVG at `path`; `active` while what it opens is open.
pub fn icon_button(ui: &mut Ui, path: &'static str, active: bool) -> Response {
    let color = if active {
        P::accent_text()
    } else {
        let own = Control::IconButton.style().foreground;
        own.unwrap_or_else(P::text_secondary)
    };
    round_button(ui, path, color, active)
}

/// An [`icon_button`] for the main thing to do.
pub fn main_icon_button(ui: &mut Ui, path: &'static str) -> Response {
    round_button(ui, path, P::accent_text(), false)
}

fn round_button(ui: &mut Ui, path: &'static str, color: Color32, active: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(icon_button_size(), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, active, name(path)));
    if ui.is_rect_visible(rect) {
        let style = Control::IconButton.style();
        let raised = active || response.hovered() || response.has_focus();
        let fill = if raised {
            style.hover.unwrap_or_else(P::surface_elevated)
        } else {
            style.background.unwrap_or(Color32::TRANSPARENT)
        };
        let border = if response.has_focus() {
            Stroke::new(1.0, P::accent())
        } else {
            style.stroke()
        };
        let radius = style.radius.unwrap_or(rect.size().min_elem() / 2.0);
        ui.painter()
            .rect(rect, radius, fill, border, StrokeKind::Inside);
        let area = egui::Rect::from_center_size(rect.center(), Vec2::splat(ICON));
        icon(path, ICON, color).paint_at(ui, area);
    }
    pointing(ui, response)
}

/// The buttons' font, as small as the small text.
fn small_button_font() -> FontId {
    FontId::new(Size::small(), Typeface::button().family)
}

/// A button's look.
struct Look {
    fg: Color32,
    fill: Color32,
    hovered: Color32,
    padding: Vec2,
    radius: f32,
    border: Stroke,
    font: FontId,
}

impl Look {
    /// This look with what `style` sets.
    fn themed(self, style: Style) -> Self {
        Self {
            fg: style.foreground.unwrap_or(self.fg),
            fill: style.background.unwrap_or(self.fill),
            hovered: style.hover.unwrap_or(self.hovered),
            padding: style.padding.unwrap_or(self.padding),
            radius: style.radius.unwrap_or(self.radius),
            border: style.stroke(),
            font: self.font,
        }
    }
}

/// Drawn here rather than with egui's button, whose colors can only be changed in a scope,
/// and a scope doesn't go to the next line where it doesn't fit.
fn labeled_button(ui: &mut Ui, label: String, look: &Look, active: bool) -> Response {
    let font = look.font.clone();
    let galley = ui.painter().layout_no_wrap(label.clone(), font, look.fg);
    let mut size = galley.size() + look.padding * 2.0;
    if ui.layout().horizontal_justify() {
        size.x = size.x.max(ui.available_width());
    }
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, active, &label));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            look.hovered
        } else {
            look.fill
        };
        let border = if response.has_focus() {
            Stroke::new(1.0, P::accent_text())
        } else {
            look.border
        };
        ui.painter()
            .rect(rect, look.radius, fill, border, StrokeKind::Inside);
        let at = rect.center() - galley.size() / 2.0;
        ui.painter().galley(at, galley, look.fg);
    }
    pointing(ui, response)
}

/// `style`, without its colors if the control's own ones are `telling`.
fn unless(telling: bool, style: Style) -> Style {
    if telling { style.shape() } else { style }
}

/// A button saying `label`.
pub fn text_button(ui: &mut Ui, label: impl Into<String>, kind: ButtonKind) -> Response {
    let raised = (P::surface_elevated(), P::surface_hover());
    let (fg, (fill, hovered)) = match kind {
        ButtonKind::Primary => (P::on_accent(), (P::accent(), P::accent_hover())),
        ButtonKind::Plain => (P::text_primary(), raised),
        ButtonKind::Danger => (P::danger(), raised),
        ButtonKind::Quiet => (P::accent_text(), (Color32::TRANSPARENT, raised.0)),
    };
    let look = Look {
        fg,
        fill,
        hovered,
        padding: Vec2::new(12.0, 6.0),
        radius: 8.0,
        border: Stroke::NONE,
        font: Typeface::button(),
    };
    let style = Control::Button.style();
    let look = look.themed(unless(kind != ButtonKind::Plain, style));
    labeled_button(ui, label.into(), &look, false)
}

/// A small rounded button of a group, such as a tab or a filter.
pub fn chip(ui: &mut Ui, label: impl Into<String>, active: bool) -> Response {
    let (fg, fill, hovered) = if active {
        (P::on_accent(), P::accent(), P::accent_hover())
    } else {
        let hovered = P::surface_selected_hover();
        (P::text_primary(), P::surface_elevated(), hovered)
    };
    let look = Look {
        fg,
        fill,
        hovered,
        padding: Vec2::new(12.0, 4.0),
        radius: 13.0,
        border: Stroke::NONE,
        font: small_button_font(),
    };
    let look = look.themed(unless(active, Control::Chip.style()));
    labeled_button(ui, label.into(), &look, active)
}

/// A tab of a bar, underlined while it is shown.
pub fn tab(ui: &mut Ui, label: impl Into<String>, active: bool) -> Response {
    let look = Look {
        fg: if active {
            P::accent_text()
        } else {
            P::text_secondary()
        },
        fill: Color32::TRANSPARENT,
        hovered: Color32::TRANSPARENT,
        padding: Vec2::new(8.0, 5.0),
        radius: 0.0,
        border: Stroke::NONE,
        font: small_button_font(),
    };
    let look = look.themed(unless(active, Control::Tab.style()));
    let response = labeled_button(ui, label.into(), &look, active);
    if active {
        let line = Stroke::new(2.0, P::accent_text());
        let rect = response.rect;
        ui.painter().hline(rect.x_range(), rect.bottom(), line);
    }
    response
}

/// `response`, with the hand over it that shows it can be clicked.
pub fn pointing(ui: &Ui, response: Response) -> Response {
    if response.hovered() && ui.is_enabled() {
        ui.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// How wide a menu of [`menu_item`]s with these `labels` has to be.
pub fn menu_width<'a>(ui: &Ui, labels: impl Iterator<Item = &'a str>) -> f32 {
    let font = Typeface::button();
    let widths = labels.map(|label| {
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font.clone(), P::text_primary());
        galley.size().x
    });
    widths.fold(0.0, f32::max) + 2.0 * ui.spacing().button_padding.x + 2.0
}

/// An entry of a menu, as wide as the menu; `danger` for what destroys something.
pub fn menu_item(ui: &mut Ui, label: impl Into<String>, danger: bool) -> Response {
    let color = if danger {
        P::danger()
    } else {
        let own = Control::Menu.style().foreground;
        own.unwrap_or_else(P::text_primary)
    };
    let label = styled(label, Typeface::button(), color);
    let wide = Vec2::new(ui.available_width(), 0.0);
    let response = ui
        .with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            if let Some(hover) = Control::Menu.style().hover {
                widgets.hovered.weak_bg_fill = hover;
                widgets.active.weak_bg_fill = hover;
            }
            ui.add(Button::new(label).min_size(wide))
        })
        .inner;
    pointing(ui, response)
}

/// An emoji to pick, in a square `size` wide.
pub fn emoji_button(ui: &mut Ui, emoji: &str, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, emoji));
    if ui.is_rect_visible(rect) {
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 8.0, P::surface_elevated());
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            emoji,
            egui::FontId::proportional(size * 0.55),
            P::text_primary(),
        );
    }
    pointing(ui, response)
}
