//! Rows of a list.

use egui::{
    Align2, Color32, CornerRadius, FontId, Rect, Response, Role, Sense, TextWrapMode, Ui,
    WidgetInfo, WidgetText, pos2, vec2,
};

use crate::{
    atoms::{
        avatar::{Avatar, paint_avatar},
        button::pointing,
        label::{bold_font, line, strong, text},
        tag::unread_colors,
    },
    icons::icon,
    tokens::{NightPalette as P, Size},
};

/// Width of an avatar in a [`chat_row`].
const AVATAR: f32 = 44.0;

/// A chat or a forum's topic in a list.
#[derive(Debug, Clone, Default)]
pub struct ChatRow<'a> {
    /// Its picture, if they are shown.
    pub avatar: Option<Avatar<'a>>,
    /// Its name.
    pub title: &'a str,
    /// The time, after a read mark.
    pub time: &'a str,
    /// The last message.
    pub snippet: &'a str,
    /// The word before a draft.
    pub draft: Option<&'a str>,
    /// Someone mentioned the user.
    pub mentioned: bool,
    /// How many messages are unread.
    pub unread: i32,
    /// It makes no sound.
    pub muted: bool,
    /// The SVG shown in the place of the count when all is read.
    pub icon: Option<&'static str>,
    /// It is open.
    pub selected: bool,
}

/// Writes `text` at the left of `area`, cut where it ends.
fn cut(ui: &Ui, area: Rect, text: &str, font: FontId, color: Color32) {
    let galley = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        area.width().max(0.0),
        font,
    );
    let at = pos2(area.left(), area.center().y - galley.size().y / 2.0);
    ui.painter()
        .galley_with_override_text_color(at, galley, color);
}

/// A row for `row`, as wide as there is space.
pub fn chat_row(ui: &mut Ui, row: &ChatRow<'_>) -> Response {
    let size = vec2(ui.available_width(), 46.0 + Size::sm() * 2.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(Role::Button, ui.is_enabled(), row.selected, row.title)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hovered = response.hovered() || response.has_focus();
    let bg = match (row.selected, hovered) {
        (true, false) => P::surface_selected(),
        (true, true) => P::surface_selected_hover(),
        (false, true) => P::surface_hover(),
        (false, false) => P::surface(),
    };
    ui.painter().rect_filled(rect, 0.0, bg);

    let mut inner = rect.shrink2(vec2(10.0, 0.0));
    if let Some(avatar) = row.avatar {
        let at = Rect::from_center_size(
            pos2(inner.left() + AVATAR / 2.0, inner.center().y),
            vec2(AVATAR, AVATAR),
        );
        paint_avatar(ui, at, avatar);
        inner.set_left(inner.left() + AVATAR + 11.0);
    }
    let (meta, snippet) = if row.selected {
        (P::meta_out(), P::text_primary())
    } else {
        (P::text_secondary(), P::text_secondary())
    };

    let middle = inner.center().y;
    let mut top = Rect::from_x_y_ranges(inner.x_range(), middle - 21.0..=middle - 1.0);
    let mut bottom = Rect::from_x_y_ranges(inner.x_range(), middle + 1.0..=middle + 21.0);
    let time = ui.painter().text(
        top.right_center(),
        Align2::RIGHT_CENTER,
        row.time,
        FontId::proportional(Size::micro()),
        meta,
    );
    top.set_right(time.left() - 6.0);
    cut(
        ui,
        top,
        row.title,
        bold_font(Size::body()),
        P::text_primary(),
    );

    let mut right = bottom.right();
    let mut badge = |label: &str, (bg, fg): (Color32, Color32)| {
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), bold_font(Size::micro()), fg);
        let size = vec2((galley.size().x + 12.0).max(18.0), galley.size().y + 3.0);
        let at = Rect::from_center_size(pos2(right - size.x / 2.0, bottom.center().y), size);
        ui.painter().rect_filled(at, CornerRadius::same(9), bg);
        ui.painter()
            .galley(at.center() - galley.size() / 2.0, galley, fg);
        right -= size.x + 6.0;
    };
    if row.unread > 0 {
        badge(
            &row.unread.to_string(),
            unread_colors(row.selected, row.muted),
        );
    }
    if row.mentioned {
        badge("@", (P::badge_unread(), P::on_accent()));
    }
    if let Some(path) = row.icon.filter(|_| row.unread == 0) {
        let at = Rect::from_center_size(pos2(right - 7.0, bottom.center().y), vec2(14.0, 14.0));
        icon(path, 14.0, meta).paint_at(ui, at);
        right -= 20.0;
    }
    bottom.set_right(right);
    if let Some(draft) = row.draft {
        let at = ui.painter().text(
            bottom.left_center(),
            Align2::LEFT_CENTER,
            draft,
            FontId::proportional(Size::small()),
            P::danger(),
        );
        bottom.set_left(at.right() + 4.0);
    }
    let font = FontId::proportional(Size::small());
    cut(ui, bottom, row.snippet, font, snippet);
    pointing(ui, response)
}

/// `primary` over `secondary` (left out when empty), after the SVG at `path`; `clickable`
/// adds the hover and the pointer.
pub fn two_line_row(
    ui: &mut Ui,
    path: Option<&'static str>,
    primary: &str,
    secondary: &str,
    clickable: bool,
) -> Response {
    let behind = ui.painter().add(egui::Shape::Noop);
    let start = ui.next_widget_position();
    let width = ui.available_width();
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let inner = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                if let Some(path) = path {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add(icon(path, 16.0, P::text_secondary()));
                }
                line(ui, text(primary, Size::body(), P::text_primary()));
            });
            if !secondary.is_empty() {
                line(ui, text(secondary, Size::small(), P::text_secondary()));
            }
        });
    let rect = Rect::from_min_size(start, vec2(width, inner.response.rect.height()));
    let sense = if clickable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    let kind = if clickable { Role::Button } else { Role::Label };
    response.widget_info(|| WidgetInfo::labeled(kind, ui.is_enabled(), primary));
    if !clickable {
        return response;
    }
    if response.hovered() || response.has_focus() {
        let back = egui::Shape::rect_filled(rect, 8.0, P::surface_hover());
        ui.painter().set(behind, back);
    }
    pointing(ui, response)
}

/// A person: the avatar, the name over the status, and what they are in the group.
pub fn person_row(ui: &mut Ui, avatar: Avatar<'_>, name: &str, status: &str, role: Option<&str>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let online = avatar.online;
        crate::atoms::avatar::avatar(ui, avatar, 34.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(role) = role {
                ui.label(text(role, Size::small(), P::accent_text()));
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                line(ui, strong(name, Size::small(), P::text_primary()));
                if !status.is_empty() {
                    let color = if online {
                        P::accent_text()
                    } else {
                        P::text_secondary()
                    };
                    line(ui, text(status, Size::small(), color));
                }
            });
        });
    });
}
