//! Monochrome outline SVG icons modeled after official Telegram Desktop.
//!
//! Each `(Icon, IconTone)` pair is parsed once into a cached [`usvg::Tree`] and
//! rendered via [`xilem::view::svg`], so icon views allocate zero SVG parse work
//! on subsequent frames.

use std::sync::{Arc, OnceLock};

use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::Dimensions,
    },
    style::Style,
    view::{ObjectFit, sized_box, svg},
};

/// Icon glyphs matching official Telegram Desktop's toolbar, sidebar, and composer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Sidebar hamburger menu (`☰`).
    Menu,
    /// Search magnifying glass.
    Search,
    /// Pinned message / chat pin.
    Pin,
    /// Right-hand info/profile panel icon.
    Info,
    /// Vertical 3-dot overflow menu (`⋮`).
    MoreVertical,
    /// Horizontal 3-dot message action menu (`⋯`).
    MoreHorizontal,
    /// Paperclip file attachment.
    Attach,
    /// Clipboard paste attachment.
    Paste,
    /// Smiley face for stickers / emoji.
    Emoji,
    /// Notifications enabled bell.
    Bell,
    /// Notifications muted bell with slash.
    BellOff,
    /// Telegram paper-plane send icon.
    Send,
    /// Close modal / panel `×`.
    Close,
    /// Forum topics icon.
    Topics,
    /// External link icon.
    Link,
}

/// Tint color preset for monochrome icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconTone {
    /// Standard muted Telegram Desktop icon color (`#7F91A4`).
    Muted,
    /// Active / primary Telegram blue (`#6AB2F2`).
    Accent,
    /// Subtle light tint for icons inside outgoing bubbles (`#82B1D9`).
    OnOutgoing,
}

impl IconTone {
    const fn hex(self) -> &'static str {
        match self {
            Self::Muted => "#7F91A4",
            Self::Accent => "#6AB2F2",
            Self::OnOutgoing => "#82B1D9",
        }
    }
}

fn svg_markup(icon: Icon, color: &str) -> String {
    match icon {
        Icon::Menu => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round"><line x1="4" y1="6" x2="20" y2="6"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="18" x2="20" y2="18"/></svg>"##
        ),
        Icon::Search => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><line x1="20" y1="20" x2="16.2" y2="16.2"/></svg>"##
        ),
        Icon::Pin => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M14.5 4.5l5 5-2 2-1.5-.5-3.5 3.5.5 2.5-1.5 1.5-3.5-3.5-4 4-1-1 4-4-3.5-3.5 1.5-1.5 2.5.5 3.5-3.5-.5-1.5 2-2z"/></svg>"##
        ),
        Icon::Info => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2.5"/><line x1="15" y1="4" x2="15" y2="20"/></svg>"##
        ),
        Icon::MoreVertical => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="{color}"><circle cx="12" cy="5.5" r="1.7"/><circle cx="12" cy="12" r="1.7"/><circle cx="12" cy="18.5" r="1.7"/></svg>"##
        ),
        Icon::MoreHorizontal => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="{color}"><circle cx="5.5" cy="12" r="1.7"/><circle cx="12" cy="12" r="1.7"/><circle cx="18.5" cy="12" r="1.7"/></svg>"##
        ),
        Icon::Attach => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 11.5l-8.8 8.8a5 5 0 0 1-7.1-7.1l9.2-9.2a3.3 3.3 0 0 1 4.7 4.7l-9.2 9.2a1.7 1.7 0 0 1-2.4-2.4l8.1-8.1"/></svg>"##
        ),
        Icon::Paste => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="5" width="14" height="16" rx="2"/><path d="M9 5V3.5A1.5 1.5 0 0 1 10.5 2h3A1.5 1.5 0 0 1 15 3.5V5"/></svg>"##
        ),
        Icon::Emoji => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M8.5 14.5a4 4 0 0 0 7 0"/><circle cx="9" cy="10" r="1" fill="{color}" stroke="none"/><circle cx="15" cy="10" r="1" fill="{color}" stroke="none"/></svg>"##
        ),
        Icon::Bell => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M18 16H6l1.5-2V10a4.5 4.5 0 0 1 9 0v4L18 16z"/><path d="M10 19a2 2 0 0 0 4 0"/></svg>"##
        ),
        Icon::BellOff => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M18 16H6l1.5-2V10a4.5 4.5 0 0 1 9 0v4"/><path d="M10 19a2 2 0 0 0 4 0"/><line x1="4" y1="4" x2="20" y2="20"/></svg>"##
        ),
        Icon::Send => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="{color}"><path d="M3.4 20.4l17.4-7.5c.8-.3.8-1.5 0-1.8L3.4 3.6c-.7-.3-1.4.3-1.2 1.1l2 6.3 9.3 1-9.3 1-2 6.3c-.2.8.5 1.4 1.2 1.1z"/></svg>"##
        ),
        Icon::Close => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round"><line x1="6" y1="6" x2="18" y2="18"/><line x1="18" y1="6" x2="6" y2="18"/></svg>"##
        ),
        Icon::Topics => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round"><line x1="5" y1="9" x2="19" y2="9"/><line x1="5" y1="15" x2="19" y2="15"/><line x1="10" y1="4" x2="8" y2="20"/><line x1="16" y1="4" x2="14" y2="20"/></svg>"##
        ),
        Icon::Link => format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.1 0l2.8-2.8a5 5 0 0 0-7.1-7.1L11.2 4.7"/><path d="M14 11a5 5 0 0 0-7.1 0L4.1 13.8a5 5 0 0 0 7.1 7.1l1.6-1.6"/></svg>"##
        ),
    }
}

const ALL_ICONS: [Icon; 15] = [
    Icon::Menu,
    Icon::Search,
    Icon::Pin,
    Icon::Info,
    Icon::MoreVertical,
    Icon::MoreHorizontal,
    Icon::Attach,
    Icon::Paste,
    Icon::Emoji,
    Icon::Bell,
    Icon::BellOff,
    Icon::Send,
    Icon::Close,
    Icon::Topics,
    Icon::Link,
];

const ALL_TONES: [IconTone; 3] = [IconTone::Muted, IconTone::Accent, IconTone::OnOutgoing];

fn icon_index(icon: Icon) -> usize {
    match icon {
        Icon::Menu => 0,
        Icon::Search => 1,
        Icon::Pin => 2,
        Icon::Info => 3,
        Icon::MoreVertical => 4,
        Icon::MoreHorizontal => 5,
        Icon::Attach => 6,
        Icon::Paste => 7,
        Icon::Emoji => 8,
        Icon::Bell => 9,
        Icon::BellOff => 10,
        Icon::Send => 11,
        Icon::Close => 12,
        Icon::Topics => 13,
        Icon::Link => 14,
    }
}

fn tone_index(tone: IconTone) -> usize {
    match tone {
        IconTone::Muted => 0,
        IconTone::Accent => 1,
        IconTone::OnOutgoing => 2,
    }
}

/// Returns a cached [`Arc<usvg::Tree>`] for the requested icon and tint.
pub fn icon_tree(icon: Icon, tone: IconTone) -> Arc<usvg::Tree> {
    static CACHE: OnceLock<Vec<Arc<usvg::Tree>>> = OnceLock::new();
    let table = CACHE.get_or_init(|| {
        let opts = usvg::Options::default();
        let mut out = Vec::with_capacity(ALL_ICONS.len() * ALL_TONES.len());
        for ic in ALL_ICONS {
            for t in ALL_TONES {
                let markup = svg_markup(ic, t.hex());
                let tree = usvg::Tree::from_str(&markup, &opts)
                    .expect("built-in Telegram SVG icon must parse");
                out.push(Arc::new(tree));
            }
        }
        out
    });
    Arc::clone(&table[icon_index(icon) * ALL_TONES.len() + tone_index(tone)])
}

/// Fixed-size monochrome SVG icon view.
pub fn svg_icon<State: 'static>(
    icon: Icon,
    tone: IconTone,
    size_px: f64,
) -> impl WidgetView<State> + use<State> {
    sized_box(
        svg(icon_tree(icon, tone))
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

/// Crisp vector QR code card (white quiet-zone container with rounded corners).
pub fn qr_code_card<State: 'static>(
    tree: Arc<usvg::Tree>,
    size_px: f64,
) -> impl WidgetView<State> + use<State> {
    sized_box(
        svg(tree)
            .decorative(false)
            .with_alt_text("Telegram login QR code")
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
mod tests {
    use super::*;

    #[test]
    fn all_builtin_icons_parse() {
        for icon in ALL_ICONS {
            for tone in ALL_TONES {
                let tree = icon_tree(icon, tone);
                assert!(tree.size().width() > 0.0);
                assert!(tree.size().height() > 0.0);
            }
        }
    }
}
