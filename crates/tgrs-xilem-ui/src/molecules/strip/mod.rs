//! The lines about a message that is somewhere else: the one replied to or edited over the
//! text being written, and the pinned ones.

use xilem::{
    WidgetView,
    masonry::{
        imaging::Painter,
        kurbo::{Rect, Size},
        layout::{Dim, Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, ZStackExt, canvas, flex_col, flex_row, sized_box, zstack},
};

use crate::{
    atoms::{
        button::{PanelButton, PanelLook, panel_button},
        line::line,
        push_button::button,
    },
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Face, Theme},
};

#[cfg(test)]
mod tests;

/// How many parts of a pinned message's bar are seen at once.
const SHOWN_PARTS: usize = 4;
/// How strong the color of those of the others is.
const OTHER_PART: f32 = 1.0 / 3.0;

/// `title` over what the message says, with `gap` between them.
fn strip_words<State: 'static>(
    title: &str,
    says: &str,
    gap: f64,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let face = Face::new(None, theme.spacing.strip_text as f32, false);
    let says = (!says.is_empty()).then(|| line(says, face, theme.palette.strip_text));
    let words = flex_col((line(title, face.bold(), theme.palette.accent_text), says))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(gap))
        .height(Dim::MaxContent);
    // Their middle is over that of the line by half of this
    sized_box(words).padding(Padding::bottom(Length::px(theme.spacing.strip_bottom)))
}

/// The room of a [`strip_button`] at its icon's sides.
fn button_room(theme: &Theme) -> f64 {
    theme.spacing.strip_button + theme.spacing.strip_button_padding * 2.0
}

/// The button of a line, with the SVG at `path` drawn `size` wide; it takes the same room
/// whatever that is.
pub fn strip_button<State: 'static>(
    path: &'static str,
    size: f64,
    theme: Theme,
    on_click: impl Fn(&mut State) + Send + Sync + 'static,
) -> impl WidgetView<State> {
    let button = PanelButton {
        icon: Some(path),
        color: Some(theme.palette.strip_button).filter(|color| color.components[3] > 0.0),
        ..PanelButton::default()
    };
    let look = PanelLook {
        icon: size,
        padding: [((button_room(&theme) - size) / 2.0).max(0.0); 2],
    };
    panel_button(button, look, theme, on_click)
}

/// The line over the text being written: `title` over what the message says, with the SVG at
/// `path` before them if the theme has it there, and `button` after.
pub fn banner<State: 'static, B: WidgetView<State>>(
    path: &'static str,
    title: &str,
    says: &str,
    button: B,
    theme: Theme,
) -> impl WidgetView<State> + use<State, B> {
    let sizes = theme.spacing;
    let mark = (sizes.banner_icon > 0.0).then(|| {
        let mark = svg_icon(path, theme.palette.strip_icon, sizes.banner_icon);
        // Before the space that is between the text and the button too
        let after = (sizes.banner_icon_gap - sizes.banner_gap).max(0.0);
        sized_box(mark).padding(Padding::right(Length::px(after)))
    });
    let words = strip_words(title, says, sizes.banner_line_gap, theme);
    let whole = flex_row((mark, words.flex(1.0), button))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(sizes.banner_gap));
    let height = match sizes.banner_height {
        height if height > 0.0 => Length::px(height).into(),
        _ => Dim::MaxContent,
    };
    sized_box(whole)
        .padding(Padding {
            left: Length::px(sizes.banner_left),
            right: Length::px(sizes.banner_right),
            top: Length::px(sizes.banner_y),
            bottom: Length::px(sizes.banner_y),
        })
        .dims((Dim::Stretch, height))
        .background_color(theme.palette.surface)
}

/// One of the pinned messages: `title` over what it says, after `bar` and before `button`,
/// in all the space there is.
pub fn pinned<State: 'static, B: WidgetView<State>, F: Fn(&mut State) + Send + Sync + 'static>(
    bar: Bar,
    title: &str,
    says: &str,
    strip_button: B,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, B, F> {
    let sizes = theme.spacing;
    let words = strip_words(title, says, sizes.pinned_line_gap, theme);
    let marked = flex_row((pinned_bar(bar, theme), words.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(sizes.pinned_bar_gap));
    let beside = sizes.pinned_gap + button_room(&theme) + sizes.pinned_right;
    let marked = sized_box(marked)
        .padding(Padding {
            left: Length::px(sizes.pinned_left),
            right: Length::px(beside),
            ..Padding::ZERO
        })
        .dims((Dim::Stretch, Dim::Stretch));
    let strip = button(marked, on_click)
        .with_class("pinned")
        .dims((Dim::Stretch, Dim::Stretch));
    let right = Padding::right(Length::px(sizes.pinned_right));
    let list = sized_box(strip_button).padding(right);
    zstack((strip, list.alignment(UnitPoint::RIGHT)))
}

/// What the bar beside a pinned message shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    /// Nothing but that it is one.
    Whole,
    /// A part for each of `count`, from the oldest at the top; that of the shown one, the
    /// `shown`th from there, stands out. Four fit.
    Parts {
        /// From 0.
        shown: usize,
        /// How many are pinned.
        count: usize,
    },
}

fn pinned_bar<State: 'static>(bar: Bar, theme: Theme) -> impl WidgetView<State> + use<State> {
    let [width, height] = [theme.spacing.pinned_bar, theme.spacing.pinned_bar_height];
    let color = theme.palette.pinned_bar;
    canvas(move |_: &mut State, _, scene, size: Size| {
        let (shown, count, corners) = match bar {
            Bar::Whole => (0, 1, (width / 2.0).max(2.0)),
            Bar::Parts { shown, count } => (shown, count, width / 2.0),
        };
        let parts = BarParts::new(shown, count, height, width);
        let mut painter = Painter::new(scene);
        painter.push_fill_clip(size.to_rect());
        for at in 0..count {
            let top = at as f64 * (parts.size + width) - parts.scrolled;
            if top >= height || top + parts.size <= 0.0 {
                continue;
            }
            let part = Rect::new(0.0, top, width, top + parts.size);
            let color = if at == shown {
                color
            } else {
                color.multiply_alpha(OTHER_PART)
            };
            painter.fill(part.to_rounded_rect(corners), color).draw();
        }
        painter.pop_clip();
    })
    .dims((Length::px(width), Length::px(height)))
}

/// Where the parts of a bar are.
#[derive(Debug, PartialEq)]
struct BarParts {
    /// The height of each.
    size: f64,
    /// How far they are up.
    scrolled: f64,
}

impl BarParts {
    /// `count` parts `gap` apart in a bar `height` high, of which the `shown`th is in view,
    /// in the middle if there are others on both sides.
    fn new(shown: usize, count: usize, height: f64, gap: f64) -> Self {
        let fitting = count.clamp(1, SHOWN_PARTS) as f64;
        let size = (height - (fitting - 1.0) * gap) / fitting;
        let all = count as f64 * (size + gap) - gap;
        let middle = shown as f64 * (size + gap) - (height - size) / 2.0;
        Self {
            size,
            scrolled: middle.min(all - height).max(0.0),
        }
    }
}
