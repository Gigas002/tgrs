//! Buttons.

use std::sync::Arc;

use egui::{
    Button, Color32, FontId, Galley, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use super::label::styled;
use crate::{
    icons::{icon, name},
    tokens::{Control, NightPalette as P, Size, Style, Typeface},
};

/// Width and height of the icon in an [`icon_button`].
const ICON: f32 = 20.0;
/// Between the icon and the text of a [`PanelButton`].
const ICON_GAP: f32 = 6.0;

/// Around the icon in an [`icon_button`].
fn icon_padding() -> Vec2 {
    let padding = Control::IconButton.style().padding;
    padding.unwrap_or(Vec2::splat(7.0))
}

/// A button of a panel, with an icon, a text or both.
#[derive(Debug, Clone, Copy, Default)]
pub struct PanelButton<'a> {
    /// The SVG's path.
    pub icon: Option<&'static str>,
    /// Its text.
    pub text: Option<&'a str>,
    /// What it opens is open, or what it turns on is on.
    pub active: bool,
    /// It is the main thing to do.
    pub main: bool,
}

impl PanelButton<'_> {
    fn color(&self) -> Color32 {
        if self.active || self.main {
            P::accent_text()
        } else {
            let own = Control::IconButton.style().foreground;
            own.unwrap_or_else(P::text_secondary)
        }
    }

    fn label(&self, ui: &Ui) -> Option<Arc<Galley>> {
        let text = self.text?.to_owned();
        let painter = ui.painter();
        Some(painter.layout_no_wrap(text, Typeface::button(), self.color()))
    }

    /// How big it is.
    pub fn size(&self, ui: &Ui) -> Vec2 {
        let mut inner = vec2(0.0, ICON);
        if let Some(label) = self.label(ui) {
            inner = inner.max(label.size());
        }
        if self.icon.is_some() {
            let gap = if self.text.is_some() { ICON_GAP } else { 0.0 };
            inner.x += ICON + gap;
        }
        inner + 2.0 * icon_padding()
    }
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
    let button = PanelButton {
        icon: Some(path),
        active,
        ..PanelButton::default()
    };
    panel_button(ui, &button)
}

/// Draws `button`, with round ends.
pub fn panel_button(ui: &mut Ui, button: &PanelButton<'_>) -> Response {
    let (rect, response) = ui.allocate_exact_size(button.size(ui), Sense::click());
    let enabled = ui.is_enabled();
    let called = button.text.or(button.icon.map(name)).unwrap_or_default();
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, button.active, called));
    if ui.is_rect_visible(rect) {
        let style = Control::IconButton.style();
        let raised = button.active || response.hovered() || response.has_focus();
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
        let mut inner = rect.shrink2(icon_padding());
        if let Some(path) = button.icon {
            let at = inner.left_center() + vec2(ICON / 2.0, 0.0);
            let area = Rect::from_center_size(at, Vec2::splat(ICON));
            icon(path, ICON, button.color()).paint_at(ui, area);
            inner.min.x += ICON + ICON_GAP;
        }
        if let Some(label) = button.label(ui) {
            let at = pos2(inner.left(), inner.center().y - label.size().y / 2.0);
            ui.painter().galley(at, label, button.color());
        }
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
    let raised = (P::surface_elevated(), P::surface_elevated_hover());
    let (fg, (fill, hovered)) = match kind {
        ButtonKind::Primary => (P::on_accent(), (P::button(), P::accent())),
        ButtonKind::Plain => (P::text_primary(), raised),
        ButtonKind::Danger => (P::danger(), raised),
        ButtonKind::Quiet => (P::accent_text(), (Color32::TRANSPARENT, raised.0)),
    };
    let look = Look {
        fg,
        fill,
        hovered,
        padding: Vec2::new(12.0, 6.0),
        radius: Size::radius(),
        border: Stroke::NONE,
        font: Typeface::button(),
    };
    let style = Control::Button.style();
    let look = look.themed(unless(kind != ButtonKind::Plain, style));
    labeled_button(ui, label.into(), &look, false)
}

/// A small rounded button of a group, such as a tab or a filter.
pub fn chip(ui: &mut Ui, label: impl Into<String>, active: bool) -> Response {
    chip_with_icon(ui, None, label, active)
}

/// A small rounded button with an optional leading SVG icon.
pub fn chip_with_icon(
    ui: &mut Ui,
    icon_path: Option<&'static str>,
    label: impl Into<String>,
    active: bool,
) -> Response {
    let (fg, fill, hovered) = if active {
        (P::on_accent(), P::accent(), P::accent_hover())
    } else {
        let hovered = P::surface_elevated_hover();
        (P::text_primary(), P::surface_elevated(), hovered)
    };
    let look = Look {
        fg,
        fill,
        hovered,
        padding: Vec2::new(12.0, 4.0),
        radius: Size::pill(),
        border: Stroke::NONE,
        font: small_button_font(),
    };
    let look = look.themed(unless(active, Control::Chip.style()));
    let Some(path) = icon_path else {
        return labeled_button(ui, label.into(), &look, active);
    };
    let label = label.into();
    let galley = ui
        .painter()
        .layout_no_wrap(label.clone(), look.font.clone(), look.fg);
    let icon_size = 12.0;
    let gap = 4.0;
    let inner = vec2(
        icon_size + gap + galley.size().x,
        galley.size().y.max(icon_size),
    );
    let size = inner + look.padding * 2.0;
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
        let left = rect.left() + look.padding.x;
        let icon_rect = Rect::from_center_size(
            pos2(left + icon_size / 2.0, rect.center().y),
            Vec2::splat(icon_size),
        );
        icon(path, icon_size, look.fg).paint_at(ui, icon_rect);
        let at = pos2(
            left + icon_size + gap,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(at, galley, look.fg);
    }
    pointing(ui, response)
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
    // Reserve space for a leading 15px icon + gap.
    widths.fold(0.0, f32::max) + 2.0 * ui.spacing().button_padding.x + 26.0
}

/// An entry of a menu, as wide as the menu; `danger` for what destroys something.
pub fn menu_item(
    ui: &mut Ui,
    icon_path: Option<&'static str>,
    label: impl Into<String>,
    danger: bool,
) -> Response {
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
            let btn = match icon_path {
                Some(path) => Button::image_and_text(icon(path, 15.0, color), label),
                None => Button::new(label),
            };
            ui.add(btn.min_size(wide))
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
            ui.painter()
                .rect_filled(rect, Size::radius(), P::surface_elevated());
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
