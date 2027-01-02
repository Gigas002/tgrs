//! gpui-component's theme in the colors of [`NightPalette`], so its widgets look like the
//! rest of the app.

use std::cell::RefCell;

use gpui::{App, DefiniteLength, Font, FontFallbacks, Hsla, SharedString, font, px, relative};
use gpui_component::{Theme, ThemeMode, scroll::ScrollbarMode};

use super::{Control, NightPalette as P};

/// Corners of menus and popovers.
const RADIUS_LARGE: f32 = 10.0;
/// Corners of a window without a frame by the system, as in Telegram Desktop.
const WINDOW_RADIUS: f32 = 6.0;

thread_local! {
    /// GPUI draws on one thread.
    static FALLBACK: RefCell<Option<FontFallbacks>> = const { RefCell::new(None) };
}

/// The font families for what the text's lacks, in this order. What is drawn
/// after another call has its families.
pub fn install_fallback(families: Vec<String>) {
    FALLBACK.set(Some(FontFallbacks::from_fonts(families)));
}

/// The font of text in `family`, with the others behind it.
pub fn text_font(family: SharedString) -> Font {
    Font {
        fallbacks: FALLBACK.with_borrow(Clone::clone),
        ..font(family)
    }
}

/// The height of a line of text, for each pixel of the text: that of Rune, which the sizes of
/// the theme are made for.
pub fn text_line() -> DefiniteLength {
    relative(1.25)
}

/// Makes gpui-component's widgets use the palette, the font families and `font_size`. Has to
/// run after `gpui_component::init`, and after each [`NightPalette::install`](P::install) and
/// [`Control::install`].
pub fn install_theme(
    font_family: impl Into<SharedString>,
    code_family: impl Into<SharedString>,
    font_size: f32,
    cx: &mut App,
) {
    Theme::change(ThemeMode::Dark, None, cx);
    let menu = Control::Menu.style();
    let (font_family, code_family) = (font_family.into(), code_family.into());
    Theme::update(cx, |theme| {
        theme.font_family = font_family;
        theme.mono_font_family = code_family;
        theme.font_size = px(font_size);
        // Of menus and popovers; the atoms set their own
        theme.radius = menu.radius.unwrap_or(px(RADIUS_LARGE));
        theme.radius_lg = theme.radius;
        theme.window_radius = px(WINDOW_RADIUS);
        theme.scrollbar_mode = ScrollbarMode::Scrolling;

        let caret = Some(P::caret()).filter(|caret| caret.a > 0.0);
        let c = &mut theme.colors;
        for (color, value) in [
            (&mut c.background, P::bg()),
            (&mut c.foreground, P::text_primary()),
            (&mut c.border, P::separator()),
            (&mut c.window_border, P::title()),
            (&mut c.input, P::surface_elevated()),
            (&mut c.ring, P::accent()),
            (&mut c.caret, caret.unwrap_or_else(P::accent_text)),
            (&mut c.selection, P::text_selection()),
            (&mut c.muted, P::surface_elevated()),
            (&mut c.muted_foreground, P::placeholder()),
            (&mut c.accent, menu.hover.unwrap_or_else(P::surface_hover)),
            (&mut c.accent_foreground, P::text_primary()),
            (&mut c.popover, menu.background.unwrap_or_else(P::surface)),
            (&mut c.popover_foreground, P::text_primary()),
            (&mut c.primary, P::button()),
            (&mut c.primary_hover, P::button_hover()),
            (&mut c.primary_active, P::button_hover()),
            (&mut c.primary_foreground, P::on_accent()),
            (&mut c.secondary, P::surface_elevated()),
            (&mut c.secondary_hover, P::surface_hover()),
            (&mut c.secondary_active, P::surface_hover()),
            (&mut c.secondary_foreground, P::text_primary()),
            (&mut c.button, P::surface_elevated()),
            (&mut c.button_hover, P::surface_elevated_hover()),
            (&mut c.button_active, P::surface_elevated_hover()),
            (&mut c.button_foreground, P::text_primary()),
            (&mut c.button_primary, P::button()),
            (&mut c.button_primary_hover, P::button_hover()),
            (&mut c.button_primary_active, P::button_hover()),
            (&mut c.button_primary_foreground, P::on_accent()),
            (&mut c.danger, P::danger()),
            (&mut c.link, P::accent_text()),
            (&mut c.link_hover, P::accent_text()),
            (&mut c.link_active, P::accent_text()),
            (&mut c.tab_foreground, P::text_secondary()),
            (&mut c.tab_active_foreground, P::accent_text()),
            (&mut c.scrollbar_thumb, P::badge_muted()),
            (&mut c.scrollbar_thumb_hover, P::text_secondary()),
        ] {
            *color = Hsla::from(value);
        }
        let clear = theme.transparent;
        let c = &mut theme.colors;
        for color in [
            &mut c.tab,
            &mut c.tab_active,
            &mut c.tab_bar,
            &mut c.scrollbar,
        ] {
            *color = clear;
        }
    });
}
