//! Message bubbles: as wide as what is in them, at the left or the right.

use egui::{
    Color32, CornerRadius, Frame, Layout, Margin, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, pos2, vec2,
};

use crate::tokens::{Control, NightPalette as P, Size};

/// How big `draw` comes out in at most `max` of space, without drawing it.
pub fn measure(ui: &mut Ui, max: Vec2, draw: &mut dyn FnMut(&mut Ui)) -> Vec2 {
    let area = Rect::from_min_size(ui.max_rect().min, max);
    let mut probe = ui.new_child(
        UiBuilder::new()
            .id_salt("measure")
            .max_rect(area)
            .layout(Layout::top_down(egui::Align::Min))
            .sizing_pass()
            .invisible(),
    );
    draw(&mut probe);
    probe.min_size()
}

/// What a bubble looks like.
#[derive(Debug, Clone, Copy)]
pub struct Bubble {
    /// The user's own: at the right.
    pub outgoing: bool,
    /// Nothing around what is in it, for stickers.
    pub bare: bool,
    /// Continues a message group from the same sender.
    pub grouped: bool,
    /// Last message of its group.
    pub last_in_group: bool,
    /// Sharpen the tail corner on the last bubble of a group (`[chat] bubble_tails`).
    pub tails: bool,
}

/// Draws `draw` in `bubble` at the bottom of the space there is.
pub fn bubble(ui: &mut Ui, bubble: Bubble, draw: &mut dyn FnMut(&mut Ui)) {
    let own = if bubble.outgoing {
        P::bubble_out()
    } else {
        P::bubble_in()
    };
    let style = Control::bubble(bubble.outgoing).style();
    let (pad, radius, fill, border) = if bubble.bare {
        (vec2(2.0, 2.0), 0.0, Color32::TRANSPARENT, Stroke::NONE)
    } else {
        (
            style
                .padding
                .unwrap_or_else(|| vec2(Size::bubble_x(), Size::bubble_y())),
            style.radius.unwrap_or_else(Size::bubble_radius),
            style.background.unwrap_or(own),
            style.stroke(),
        )
    };
    // One corner points to who wrote it
    let (big, small) = (radius as u8, radius.min(Size::bubble_tail()) as u8);
    let space = ui.available_rect_before_wrap();
    let widest = space.width().min(Size::bubble_width()) - pad.x * 2.0;
    let inner = measure(ui, vec2(widest.max(0.0), f32::INFINITY), draw);
    // Rounded up, or the last word of a line may wrap
    let size = vec2(inner.x.ceil() + 0.5, inner.y) + pad * 2.0;
    let left = if bubble.outgoing {
        space.right() - size.x
    } else {
        space.left()
    };
    let rect = Rect::from_min_size(pos2(left, space.top()), size);
    let (nw, ne, sw, se) = if bubble.outgoing {
        let ne = if bubble.grouped { small } else { big };
        let se = if !bubble.last_in_group || bubble.tails {
            small
        } else {
            big
        };
        (big, ne, big, se)
    } else {
        let nw = if bubble.grouped { small } else { big };
        let sw = if !bubble.last_in_group || bubble.tails {
            small
        } else {
            big
        };
        (nw, big, sw, big)
    };
    let corners = CornerRadius { nw, ne, sw, se };
    ui.painter()
        .rect(rect, corners, fill, border, StrokeKind::Inside);
    let mut content = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(pad))
            .layout(Layout::top_down(egui::Align::Min)),
    );
    draw(&mut content);
    ui.allocate_rect(rect, Sense::hover());
}

/// Something quoted in a bubble: `draw` beside a bar of the color `bar`, on a darker
/// background. It is hovered and clicked as one.
pub fn quote(ui: &mut Ui, clickable: bool, bar: Color32, draw: impl FnOnce(&mut Ui)) -> Response {
    let sense = if clickable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let behind = ui.painter().add(egui::Shape::Noop);
    let inner = ui.scope_builder(UiBuilder::new().sense(sense), |ui| {
        Frame::new()
            .inner_margin(Margin {
                left: 9,
                right: 8,
                top: 3,
                bottom: 4,
            })
            .show(ui, |ui| {
                if !ui.is_sizing_pass() {
                    ui.set_width(ui.available_width());
                }
                ui.spacing_mut().item_spacing.y = 1.0;
                draw(ui);
            });
    });
    let response = inner.response;
    let rect = response.rect;
    let fill = if clickable && response.hovered() {
        P::surface_elevated()
    } else {
        P::reply_bg()
    };
    let line = Rect::from_min_max(rect.min, pos2(rect.left() + 2.0, rect.bottom()));
    ui.painter().set(
        behind,
        egui::Shape::Vec(vec![
            egui::Shape::rect_filled(rect, 6.0, fill),
            egui::Shape::rect_filled(line, 1.0, bar),
        ]),
    );
    if clickable {
        crate::atoms::button::pointing(ui, response)
    } else {
        response
    }
}
