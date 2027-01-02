//! A tab of a bar.

use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::Dimensions,
    },
    style::Style,
    view::{ZStackExt, sized_box, zstack},
};

use crate::{
    atoms::{
        label::{label, lettered},
        push_button::button,
    },
    classes::ClassExt,
    tokens::{Control, Theme},
};

/// A tab of a bar, underlined while it is shown.
pub fn tab<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let accent = theme.palette.accent_text;
    let color = if active {
        accent
    } else {
        let own = theme.controls.get(Control::Tab).foreground;
        own.unwrap_or(theme.palette.text_secondary)
    };
    let words = lettered(text, theme.text(theme.typography.small)).color(color);
    let tab = button(words, on_click).with_class(if active { "tab-active" } else { "tab" });
    let line = active.then(|| {
        let size = Dimensions::new(Dim::Stretch, Dim::Fixed(Length::px(2.0)));
        let line = sized_box(label("")).dims(size).background_color(accent);
        line.alignment(UnitPoint::BOTTOM)
    });
    zstack((tab, line))
}
