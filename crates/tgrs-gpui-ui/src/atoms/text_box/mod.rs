//! Text boxes, on gpui-component's.

use gpui::{
    App, Div, ElementId, Entity, Focusable, Pixels, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};

use super::button::icon;
use crate::tokens::{Control, Face, Form, Lettered, NightPalette as P, Outlined, Size, Typeface};

/// Rows the composer grows to before it scrolls.
const COMPOSER_ROWS: usize = 8;

/// Around the text of an underlined field: at its sides, over and under it.
const FIELD_PADDING: [f32; 3] = [3.0, 27.0, 6.0];

/// How a [`text_box`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A field of a form.
    Field,
    /// A field of a form that shows an example of what to type, not what it is for.
    Example,
    /// A narrow field of a form with its text in the middle, before the one it belongs to. What
    /// it is for is only said to screen readers.
    Short,
    /// The field after a [`Self::Short`] one. With a line under it, it doesn't show what it is
    /// for either.
    AfterShort,
    /// The round search box.
    Search,
    /// Only the text, on what the caller draws.
    Bare,
    /// A field for a secret.
    Secret {
        /// It has a button that shows what is typed.
        reveal: bool,
    },
}

impl Look {
    /// What the field is for is told by itself, and not by its [`InputState`]'s placeholder.
    pub fn tells_purpose(self) -> bool {
        !matches!(self, Self::Search | Self::Bare) && Form::get().underlined
    }
}

/// The height of a line in `face`.
fn line_of(face: &Face) -> Pixels {
    face.size * (20.0 / 14.0)
}

/// The height of a line in `face` in a field over its line, where there is just as much space
/// as the letters need.
fn tight_line_of(face: &Face) -> Pixels {
    face.size * 1.25
}

/// The font of a field of a form.
fn form_font() -> Face {
    let face = Typeface::input();
    Face {
        size: Form::get().text_size.unwrap_or(face.size),
        ..face
    }
}

/// `input` in `face`, in lines `line` high, in a frame with `radius` and `padding`, unless the
/// theme has others.
fn framed(input: Input, face: Face, line: Pixels, radius: Pixels, padding: [Pixels; 2]) -> Div {
    let style = Control::Input.style();
    let [x, y] = style.padding.unwrap_or(padding);
    let input = input
        .appearance(false)
        .text_color(style.foreground.unwrap_or_else(P::text_primary))
        .px(x)
        .py(y)
        .line_height(line)
        .face(face);
    div()
        .rounded(style.radius.unwrap_or(radius))
        .outlined(&style)
        .bg(style.background.unwrap_or_else(P::surface_elevated))
        .when_some(style.hover, |frame, color| {
            frame.hover(move |frame| frame.bg(color))
        })
        // Its own `h` is for several lines only
        .child(Styled::h(input, line + y * 2.0))
}

/// One line of text, in which `purpose` says what to type.
pub fn text_box(
    state: &Entity<InputState>,
    purpose: impl Into<SharedString>,
    look: Look,
    window: &Window,
    cx: &App,
) -> Div {
    let purpose = purpose.into();
    let input = Input::new(state).aria_label(purpose.clone());
    let input = match look {
        Look::Secret { reveal: true } => input.mask_toggle(),
        Look::Short => input.text_center(),
        Look::Search => return framed_search(input),
        Look::Bare => return div().child(bare(input)),
        Look::Field | Look::Example | Look::AfterShort | Look::Secret { reveal: false } => input,
    };
    if !look.tells_purpose() {
        let face = form_font();
        let line = line_of(&face);
        return framed(input, face, line, Size::radius(), [px(10.0), px(6.0)]);
    }
    let typed = state.read(cx);
    let empty = typed.value().is_empty();
    underlined(
        input,
        purpose,
        look,
        empty,
        typed.focus_handle(cx).is_focused(window),
    )
}

/// Where a field over a line says what it is for, if it does: how far under its top, and how
/// large that is compared to what is typed. It is where the text comes while the field `waits`
/// for it, and over it otherwise; an example is gone then.
fn purpose_at(look: Look, waits: bool) -> Option<(f32, f32)> {
    match look {
        Look::Short | Look::AfterShort => None,
        _ if waits => Some((FIELD_PADDING[1], 1.0)),
        Look::Example | Look::Search | Look::Bare => None,
        Look::Field | Look::Secret { .. } => Some((6.0, 0.8)),
    }
}

/// `input` over its line, which is thicker when it is `active`: typed in.
fn underlined(input: Input, purpose: SharedString, look: Look, empty: bool, active: bool) -> Div {
    let [side, top, _] = FIELD_PADDING;
    let form = form_font();
    let (line, height) = (tight_line_of(&form), field_height());
    let purpose = purpose_at(look, empty && !active).map(|(y, scale)| {
        let face = Face {
            size: form.size * scale,
            ..form.clone()
        };
        div()
            .absolute()
            .left(px(side))
            .top(px(y))
            .whitespace_nowrap()
            .text_color(P::placeholder())
            .line_height(line * scale)
            .face(face)
            .child(purpose)
    });
    let input = input
        .appearance(false)
        .text_color(P::text_primary())
        .px(px(if look == Look::AfterShort {
            side + 9.0
        } else {
            side
        }))
        .pt(px(top))
        .pb(height - px(top) - line)
        .line_height(line)
        .face(form);
    // Its own `h` is only for more lines
    let input = Styled::h(input, height);
    over_line(active).children(purpose).child(input)
}

/// The height of a field over its line, the same in every font of a size.
fn field_height() -> Pixels {
    let [_, top, bottom] = FIELD_PADDING;
    px(top) + form_font().size * 1.75 + px(bottom)
}

/// A field with nothing but its line.
fn over_line(active: bool) -> Div {
    let (height, color) = if active {
        (2.0, P::field_line_active())
    } else {
        (1.0, P::field_line())
    };
    let line = div().absolute().left_0().right_0().bottom_0();
    div()
        .relative()
        .w_full()
        .flex_shrink_0()
        .h(field_height())
        .child(line.h(px(height)).bg(color))
}

/// A field of a form that isn't typed in: a press opens something to choose from, and it shows
/// what was `chosen`. The SVG at `arrow` tells it from the others.
pub fn select(
    id: impl Into<ElementId>,
    chosen: impl Into<SharedString>,
    arrow: &'static str,
) -> Stateful<Div> {
    /// Width of the arrow's picture, over a line and in a box.
    const ARROW: [f32; 2] = [22.0, 16.0];

    let font = form_font();
    let height = if Form::get().underlined {
        tight_line_of(&font)
    } else {
        line_of(&font)
    };
    let chosen = chosen.into();
    let name = chosen.clone();
    let chosen = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .face(font)
        .line_height(height)
        .text_color(P::text_primary())
        .child(chosen);
    let arrow = |size| icon(arrow, size, P::text_secondary());
    let field = if Form::get().underlined {
        let [side, top, _] = FIELD_PADDING;
        let arrow = arrow(ARROW[0]).absolute().top(px(30.0)).right(px(side));
        let field = over_line(false).pt(px(top)).pl(px(side));
        field.pr(px(side + ARROW[0])).child(chosen).child(arrow)
    } else {
        let style = Control::Input.style();
        let [x, y] = style.padding.unwrap_or([px(10.0), px(8.0)]);
        div()
            .flex()
            .items_center()
            .gap(Size::sm())
            .px(x)
            .py(y)
            .rounded(style.radius.unwrap_or_else(Size::radius))
            .outlined(&style)
            .bg(style.background.unwrap_or_else(P::surface_elevated))
            .child(chosen)
            .child(arrow(ARROW[1]))
    };
    field
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .focusable()
        .tab_index(0)
        .cursor_pointer()
}

/// The round search box.
pub fn search_box(state: &Entity<InputState>) -> Div {
    framed_search(Input::new(state))
}

fn framed_search(input: Input) -> Div {
    let padding = [Size::search_x(), Size::search_y()];
    let face = Typeface::input();
    let line = tight_line_of(&face);
    framed(input, face, line, Size::pill(), padding)
}

/// `input` with nothing around it.
fn bare(input: Input) -> Input {
    let face = Typeface::input();
    input
        .appearance(false)
        .text_color(P::text_primary())
        .px(px(0.0))
        .py(px(0.0))
        .line_height(line_of(&face))
        .face(face)
}

/// A [`composer`]'s state: it grows with its text, and Enter sends.
pub fn composer_state(state: TextareaState) -> TextareaState {
    state.auto_grow(1, COMPOSER_ROWS).submit_on_enter(true)
}

/// Where a message is written: nothing around it to see, unless the theme gives text boxes a
/// background or a border.
pub fn composer(state: &Entity<TextareaState>) -> Div {
    let style = Control::Input.style();
    let face = Typeface::input();
    let text = Textarea::new(state)
        .appearance(false)
        .text_color(style.foreground.unwrap_or_else(P::text_primary))
        .line_height(tight_line_of(&face))
        .face(face);
    // It has a padding of its own, whatever its style says
    let own = gpui_component::Size::Medium;
    let framed = style.background.is_some() || style.line().is_some();
    let beside = if framed {
        px(10.0)
    } else {
        Size::composer_text()
    };
    let [x, y] = style.padding.unwrap_or([beside, px(6.0)]);
    div()
        .px(x)
        .py(y)
        .when(framed, |frame| {
            frame
                .rounded(style.radius.unwrap_or_else(Size::radius))
                .outlined(&style)
                .when_some(style.background, Styled::bg)
        })
        .child(div().mx(-own.input_px()).my(-own.input_py()).child(text))
}

#[cfg(test)]
mod tests;
