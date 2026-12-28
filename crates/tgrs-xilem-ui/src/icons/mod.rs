//! Icons: SVGs drawn in one color.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::Dimensions,
    },
    style::Style,
    view::{ObjectFit, sized_box, svg},
};

/// Parsed icons, by the address of their SVG and their color.
type Trees = HashMap<(usize, [u8; 4]), Arc<usvg::Tree>>;

/// The SVGs the design system draws by itself, whose `currentColor` is replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icons {
    /// Navigates back inside a panel.
    pub back: &'static str,
    /// Closes a panel.
    pub close: &'static str,
    /// Before a link.
    pub link: &'static str,
    /// On a pinned chat.
    pub pin: &'static str,
    /// Opens a message's actions.
    pub more: &'static str,
    /// A selected message, or a sent receipt.
    pub check: &'static str,
    /// A read receipt.
    pub check_double: &'static str,
    /// A custom-emoji reaction badge.
    pub star: &'static str,
    /// A message that can be selected.
    pub circle: &'static str,
}

/// `icon`, an SVG, parsed once per color. An SVG that can't be parsed draws nothing.
pub fn icon_tree(icon: &'static str, color: Color) -> Arc<usvg::Tree> {
    static TREES: LazyLock<Mutex<Trees>> = LazyLock::new(Mutex::default);
    let rgba = color.to_rgba8();
    let key = (icon.as_ptr() as usize, rgba.to_u8_array());
    let mut trees = TREES.lock().unwrap_or_else(|e| e.into_inner());
    let tree = trees.entry(key).or_insert_with(|| {
        let hex = format!("#{:02x}{:02x}{:02x}", rgba.r, rgba.g, rgba.b);
        parse_svg_tree(&icon.replace("currentColor", &hex)).unwrap_or_else(|| {
            const EMPTY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>"#;
            parse_svg_tree(EMPTY).expect("a constant SVG")
        })
    });
    Arc::clone(tree)
}

/// `icon`, an SVG, in `color`.
pub fn svg_icon<State: 'static>(
    icon: &'static str,
    color: Color,
    size_px: f64,
) -> impl WidgetView<State> + use<State> {
    sized_box(
        svg(icon_tree(icon, color))
            .decorative(true)
            .fit(ObjectFit::Contain),
    )
    .dims(Dimensions::new(
        Dim::Fixed(Length::px(size_px)),
        Dim::Fixed(Length::px(size_px)),
    ))
}

/// Re-exported SVG tree type used for parsed dynamic SVGs (such as QR codes).
pub type QrTree = usvg::Tree;

/// Parses raw SVG markup (e.g. a generated QR code) into a [`QrTree`].
pub fn parse_svg_tree(markup: &str) -> Option<Arc<QrTree>> {
    let opts = usvg::Options::default();
    usvg::Tree::from_str(markup, &opts).ok().map(Arc::new)
}

/// Crisp vector QR code card (white quiet-zone container with rounded corners);
/// `alt_text` says what it is to who can't see it.
pub fn qr_code_card<State: 'static>(
    tree: Arc<usvg::Tree>,
    size_px: f64,
    alt_text: &str,
) -> impl WidgetView<State> + use<State> {
    sized_box(
        svg(tree)
            .decorative(false)
            .with_alt_text(alt_text)
            .fit(ObjectFit::Contain),
    )
    .dims(Dimensions::new(
        Dim::Fixed(Length::px(size_px)),
        Dim::Fixed(Length::px(size_px)),
    ))
    .background_color(xilem::Color::WHITE)
    .corner_radius(Length::px(12.0))
}

#[cfg(test)]
mod tests;
