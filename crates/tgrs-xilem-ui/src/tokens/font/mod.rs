//! The font of all text, one of the system's.

use std::sync::OnceLock;

use xilem::masonry::parley::{FontFamily, FontFamilyName, GenericFamily};

static FAMILY: OnceLock<String> = OnceLock::new();

/// Makes all text use the font family `name`. The first call counts.
pub fn install_font(name: String) {
    let _ = FAMILY.set(name);
}

/// The font family of text, and where what it lacks comes from: emoji before the generic
/// family, which is every font there is, some with emoji without color.
pub fn font_family() -> FontFamily<'static> {
    let named = FAMILY
        .get()
        .map(|name| FontFamilyName::Named(name.as_str().into()));
    let rest = [GenericFamily::Emoji, GenericFamily::SansSerif].map(FontFamilyName::Generic);
    FontFamily::List(named.into_iter().chain(rest).collect())
}
