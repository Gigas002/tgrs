//! The fonts of all text: those the app gives, and no others of the system.

use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard},
};

use xilem::{
    Blob,
    masonry::parley::{
        FontContext, FontFamily, FontFamilyName, GenericFamily,
        fontique::{Collection, CollectionOptions, Script, SourceCache},
    },
};

/// The contents of a font file.
pub type FontData = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// The names of the font families of text, the first that has a character first.
static FAMILIES: RwLock<Vec<&'static str>> = RwLock::new(Vec::new());

/// `name`, kept for as long as the program runs: every text names its families anew.
pub(super) fn kept(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(name) = names.get(name) {
        return name;
    }
    let name = &*String::from(name).leak();
    names.insert(name);
    name
}

/// Makes all text drawn from now on use the font families `names`, the first that has a
/// character first.
pub fn install_fonts(names: &[String]) {
    let names = names.iter().map(|name| kept(name)).collect();
    *FAMILIES.write().unwrap_or_else(PoisonError::into_inner) = names;
}

fn families() -> RwLockReadGuard<'static, Vec<&'static str>> {
    FAMILIES.read().unwrap_or_else(PoisonError::into_inner)
}

/// The font families of text, after `own` if there is one.
pub(super) fn own_family(own: Option<&'static str>) -> FontFamily<'static> {
    let families = families();
    let names = own.into_iter().chain(families.iter().copied());
    let any = FontFamilyName::Generic(GenericFamily::SansSerif);
    FontFamily::List(
        names
            .map(|name| FontFamilyName::Named(name.into()))
            .chain([any])
            .collect(),
    )
}

/// The font families of text.
pub fn font_family() -> FontFamily<'static> {
    own_family(None)
}

/// The file of a font in which every character is a dot: Masonry can't hide what is typed
/// itself. `assets/dots.py` makes it.
pub const DOTS_FILE: &[u8] = include_bytes!("../../../assets/dots.ttf");

/// The family of [`DOTS_FILE`], for a field that nobody should read, as one of a password.
pub fn dots() -> FontFamily<'static> {
    FontFamily::Single(FontFamilyName::Named("tgrs Dots".into()))
}

/// Whether the glyphs of the font `file` are pictures, as those of Noto Color Emoji:
/// `vello_gpu` panics when it has to draw one.
fn only_pictures(file: &[u8]) -> bool {
    let number = |at: usize| Some(u32::from_be_bytes(*file.get(at..)?.first_chunk()?) as usize);
    // Of several fonts in a file the first tells
    let start = if file.starts_with(b"ttcf") {
        number(12)
    } else {
        Some(0)
    };
    let tables = start.and_then(|start| Some((start + 12, number(start + 4)? >> 16)));
    let Some((first, count)) = tables else {
        return false;
    };
    let has = |tag: &[u8]| {
        let mut starts = (0..count).map(|table| first + table * 16);
        starts.any(|at| file.get(at..at + 4) == Some(tag))
    };
    (has(b"CBDT") || has(b"sbix")) && !has(b"COLR")
}

/// What Masonry finds fonts with: only those in `files` and [`dots`], whatever text asks for, and none
/// whose glyphs are pictures. `scripts` are the families for what those of text have no letters
/// of, by the ISO 15924 code of a script.
pub fn font_context(files: Vec<FontData>, scripts: &[([u8; 4], String)]) -> FontContext {
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    collection.register_fonts(Blob::new(Arc::new(DOTS_FILE)), None);
    for file in files {
        if only_pictures((*file).as_ref()) {
            continue;
        }
        collection.register_fonts(Blob::new(file), None);
    }
    // For Masonry's own widgets, which name none
    let ids: Vec<_> = families()
        .iter()
        .filter_map(|name| collection.family_id(name))
        .collect();
    for generic in [
        GenericFamily::SansSerif,
        GenericFamily::SystemUi,
        GenericFamily::Monospace,
    ] {
        collection.set_generic_families(generic, ids.iter().copied());
    }
    for (script, family) in scripts {
        let family = collection.family_id(family);
        collection.set_fallbacks(Script::from_bytes(*script), family.into_iter());
    }
    FontContext {
        collection,
        source_cache: SourceCache::default(),
    }
}

#[cfg(test)]
mod tests;
