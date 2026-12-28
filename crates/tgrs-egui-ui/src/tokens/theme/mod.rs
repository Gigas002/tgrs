//! egui's style in the colors of [`NightPalette`] and with the system's fonts, so its
//! widgets look like the rest of the app.

use std::sync::Arc;

use egui::{
    Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke,
    TextStyle, Theme,
    epaint::text::VariationCoords,
    style::{ScrollStyle, WidgetVisuals},
    vec2,
};

use super::{Control, NightPalette as P, Size, Typeface, typeface::family_name};

/// The font family of bold text; egui has no font weights.
pub const BOLD: &str = "bold";

/// Corners of buttons and menu items.
const RADIUS: u8 = 8;
/// Corners of menus and popovers.
const RADIUS_LARGE: u8 = 10;

/// One font of the system.
pub struct FontFile {
    /// The file.
    pub data: Arc<dyn AsRef<[u8]> + Send + Sync>,
    /// Which font of the file it is.
    pub index: u32,
    /// Where on a variable font's axes it is, such as `(wght, 700)`.
    pub axes: Vec<([u8; 4], f32)>,
}

/// The fonts of the app; egui looks for no others.
#[derive(Default)]
pub struct Fonts {
    /// Of text.
    pub text: Option<FontFile>,
    /// Of bold text.
    pub bold: Option<FontFile>,
    /// Of code.
    pub code: Option<FontFile>,
    /// Of the elements that have a family of their own.
    pub own: Vec<OwnFont>,
    /// For what the font of a text lacks, the first that has it first.
    pub fallback: Vec<FontFile>,
}

/// A family some elements have. One the system lacks is the app's.
pub struct OwnFont {
    /// What the elements call it.
    pub family: String,
    /// Its regular font.
    pub regular: Option<FontFile>,
    /// Its bold one.
    pub bold: Option<FontFile>,
}

fn add(fonts: &mut FontDefinitions, name: &str, file: FontFile) {
    let mut data = FontData::from_blob(file.data, file.index);
    data.tweak.coords = VariationCoords::new(file.axes.iter().map(|(tag, at)| (tag, *at)));
    fonts.font_data.insert(name.to_owned(), Arc::new(data));
}

/// Puts `file` before the other fonts of `family`.
fn prefer(fonts: &mut FontDefinitions, family: FontFamily, name: &str, file: Option<FontFile>) {
    let Some(file) = file else {
        return;
    };
    add(fonts, name, file);
    fonts
        .families
        .entry(family)
        .or_default()
        .insert(0, name.to_owned());
}

fn definitions(fonts: Fonts) -> FontDefinitions {
    let mut all = FontDefinitions::default();
    prefer(&mut all, FontFamily::Proportional, "text", fonts.text);
    prefer(&mut all, FontFamily::Monospace, "code", fonts.code);
    let bold = FontFamily::Name(BOLD.into());
    let regular = all.families[&FontFamily::Proportional].clone();
    all.families.insert(bold.clone(), regular);
    prefer(&mut all, bold, BOLD, fonts.bold);
    for own in fonts.own {
        for (is_bold, file) in [(false, own.regular), (true, own.bold)] {
            let family = family_name(&own.family, is_bold);
            let plain = if is_bold {
                FontFamily::Name(BOLD.into())
            } else {
                FontFamily::Proportional
            };
            let others = all.families[&plain].clone();
            all.families.insert(family.clone(), others);
            prefer(&mut all, family.clone(), &family.to_string(), file);
        }
    }
    for (at, file) in fonts.fallback.into_iter().enumerate() {
        let name = format!("fallback {at}");
        add(&mut all, &name, file);
        for family in all.families.values_mut() {
            family.push(name.clone());
        }
    }
    all
}

/// Draws text in `fonts` from the next pass on, and lets egui load the app's pictures.
pub fn install_fonts(ctx: &Context, fonts: Fonts) {
    egui_extras::install_image_loaders(ctx);
    ctx.set_fonts(definitions(fonts));
}

/// Makes egui's widgets use the palette and the sizes. Has to run after each
/// [`NightPalette::install`](P::install), [`Size::install`], [`Typeface::install`] and
/// [`Control::install`].
pub fn install_style(ctx: &Context) {
    let menu = Control::Menu.style();
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|style| {
        for (kind, size) in [
            (TextStyle::Small, Size::micro()),
            (TextStyle::Body, Size::body()),
            (TextStyle::Heading, Size::heading()),
        ] {
            style.text_styles.insert(kind, FontId::proportional(size));
        }
        for (kind, font) in [
            (TextStyle::Button, Typeface::button()),
            (TextStyle::Monospace, Typeface::code()),
        ] {
            style.text_styles.insert(kind, font);
        }

        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = vec2(Size::xs(), Size::xs());
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.scroll = ScrollStyle::floating();
        if let Some(padding) = menu.padding {
            style.spacing.menu_margin = padding.into();
        }

        let v = &mut style.visuals;
        v.override_text_color = Some(P::text_primary());
        v.panel_fill = P::bg();
        v.window_fill = menu.background.unwrap_or_else(P::surface);
        v.window_stroke = match menu.stroke() {
            Stroke::NONE => Stroke::new(1.0, P::popover_border()),
            border => border,
        };
        let radius = menu
            .radius
            .map_or(CornerRadius::same(RADIUS_LARGE), Into::into);
        v.window_corner_radius = radius;
        v.menu_corner_radius = radius;
        v.popup_shadow = Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: egui::Color32::from_black_alpha(110),
        };
        v.extreme_bg_color = P::surface_elevated();
        v.faint_bg_color = P::surface_elevated();
        v.hyperlink_color = P::accent_text();
        v.error_fg_color = P::danger();
        v.selection.bg_fill = P::text_selection();
        v.selection.stroke = Stroke::new(1.0, P::text_primary());
        v.text_cursor.stroke = Stroke::new(1.5, P::accent_text());

        let widget = |bg, border| WidgetVisuals {
            bg_fill: bg,
            weak_bg_fill: bg,
            bg_stroke: border,
            corner_radius: CornerRadius::same(RADIUS),
            fg_stroke: Stroke::new(1.0, P::text_primary()),
            expansion: 0.0,
        };
        let focus = Stroke::new(1.0, P::accent());
        v.widgets.noninteractive = widget(P::surface(), Stroke::new(1.0, P::popover_border()));
        v.widgets.inactive = widget(P::surface_elevated(), Stroke::NONE);
        v.widgets.hovered = widget(P::surface_hover(), Stroke::NONE);
        v.widgets.active = widget(P::surface_hover(), focus);
        v.widgets.open = widget(P::surface_hover(), Stroke::NONE);
    });
}

#[cfg(test)]
mod tests;
