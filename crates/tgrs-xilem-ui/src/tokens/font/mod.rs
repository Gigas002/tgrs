//! The fonts of all text: those the app gives, and no others of the system.

use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard},
};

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
    text: Vec<&'static str>,
    /// Of code.
    code: &'static str,
}

static FAMILIES: RwLock<Option<Families>> = RwLock::new(None);

/// `name`, kept for as long as the program runs: every text names its families anew.
fn kept(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(name) = names.get(name) {
        return name;
    }
    let name = &*String::from(name).leak();
    names.insert(name);
    name
}

/// Makes all text drawn from now on use the font families `text`, the first that has a
/// character first, and code `code`.
pub fn install_fonts(text: &[String], code: &str) {
    let families = Families {
        text: text.iter().map(|name| kept(name)).collect(),
        code: kept(code),
    };
    *FAMILIES.write().unwrap_or_else(PoisonError::into_inner) = Some(families);
}

fn families() -> RwLockReadGuard<'static, Option<Families>> {
    FAMILIES.read().unwrap_or_else(PoisonError::into_inner)
}

fn named(name: &'static str) -> FontFamilyName<'static> {
    FontFamilyName::Named(name.into())
}

/// The families `first`, those of text and `any`, in that order.
fn list(first: Option<&'static str>, any: GenericFamily) -> FontFamily<'static> {
    let families = families();
    let text = families.iter().flat_map(|families| &families.text);
    let names = first.into_iter().chain(text.copied()).map(named);
    FontFamily::List(names.chain([FontFamilyName::Generic(any)]).collect())
}

/// The font families of text.
pub fn font_family() -> FontFamily<'static> {
    list(None, GenericFamily::SansSerif)
}

/// The font families of code.
pub fn code_family() -> FontFamily<'static> {
    let code = families().as_ref().map(|families| families.code);
    list(code, GenericFamily::Monospace)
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
    let ids: Vec<_> = families()
        .iter()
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

#[cfg(test)]
mod tests;
