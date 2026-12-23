//! The fonts of all text: those the app gives, and no others of the system.

use std::sync::{Arc, OnceLock};

use xilem::{
    Blob,
    masonry::parley::{
        FontContext, FontFamily, FontFamilyName, GenericFamily,
        fontique::{Collection, CollectionOptions, SourceCache},
    },
};

/// The contents of a font file.
pub type FontData = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// The names of the font families.
struct Families {
    /// Of text, the first that has a character first.
    text: Vec<String>,
    /// Of code.
    code: String,
}

static FAMILIES: OnceLock<Families> = OnceLock::new();

/// Makes all text use the font families `text`, the first that has a character first, and
/// code `code`. The first call counts.
pub fn install_fonts(text: Vec<String>, code: String) {
    let _ = FAMILIES.set(Families { text, code });
}

fn named(name: &'static str) -> FontFamilyName<'static> {
    FontFamilyName::Named(name.into())
}

fn text_families() -> impl Iterator<Item = FontFamilyName<'static>> {
    FAMILIES
        .get()
        .into_iter()
        .flat_map(|families| &families.text)
        .map(|name| named(name))
}

/// The font families of text.
pub fn font_family() -> FontFamily<'static> {
    let any = FontFamilyName::Generic(GenericFamily::SansSerif);
    FontFamily::List(text_families().chain([any]).collect())
}

/// The font families of code.
pub fn code_family() -> FontFamily<'static> {
    let code = FAMILIES.get().map(|families| named(&families.code));
    let any = FontFamilyName::Generic(GenericFamily::Monospace);
    FontFamily::List(
        code.into_iter()
            .chain(text_families())
            .chain([any])
            .collect(),
    )
}

/// What Masonry finds fonts with: only those in `files`, whatever text asks for.
pub fn font_context(files: Vec<FontData>) -> FontContext {
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    for file in files {
        collection.register_fonts(Blob::new(file), None);
    }
    // For Masonry's own widgets, which name none
    let ids: Vec<_> = FAMILIES
        .get()
        .into_iter()
        .flat_map(|families| &families.text)
        .filter_map(|name| collection.family_id(name))
        .collect();
    for generic in [
        GenericFamily::SansSerif,
        GenericFamily::SystemUi,
        GenericFamily::Monospace,
    ] {
        collection.set_generic_families(generic, ids.iter().copied());
    }
    FontContext {
        collection,
        source_cache: SourceCache::default(),
    }
}
