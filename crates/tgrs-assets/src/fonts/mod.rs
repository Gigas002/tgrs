//! The system's fonts, for toolkits that don't know what `sans-serif` is here.

use std::sync::Arc;

use fontique::{
    Attributes, Collection, CollectionOptions, FontStyle, FontWeight, FontWidth, GenericFamily,
    QueryFamily, SourceCache,
};

/// The generic family called `name`, as in CSS; nothing is `sans-serif`.
fn generic(name: &str) -> Option<GenericFamily> {
    match name.trim() {
        "" => Some(GenericFamily::SansSerif),
        name => GenericFamily::parse(name),
    }
}

/// The system's fonts.
pub struct Fonts {
    collection: Collection,
    sources: SourceCache,
}

/// A font of the system, for toolkits that need the file.
pub struct FontFile {
    /// The file, mapped into memory.
    pub data: Arc<dyn AsRef<[u8]> + Send + Sync>,
    /// Which font of the file it is.
    pub index: u32,
    /// Where on a variable font's axes it is, such as `(wght, 700)`.
    pub axes: Vec<([u8; 4], f32)>,
}

impl Fonts {
    /// Looks up what fonts there are.
    pub fn system() -> Self {
        Self {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: true,
            }),
            sources: SourceCache::default(),
        }
    }

    /// The font family that `name`, a family or a generic one, is on this system.
    pub fn family(&mut self, name: &str) -> String {
        let id = generic(name).and_then(|family| self.collection.generic_families(family).next());
        id.and_then(|id| self.collection.family_name(id))
            .unwrap_or(name)
            .to_owned()
    }

    /// The font of the family `name`, or of the one it is on this system; the system's
    /// `sans-serif` where there is no such family.
    pub fn file(&mut self, name: &str, bold: bool) -> Option<FontFile> {
        let family = match generic(name) {
            Some(family) => QueryFamily::Generic(family),
            None => QueryFamily::Named(name),
        };
        let weight = if bold {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        };
        let mut query = self.collection.query(&mut self.sources);
        query.set_families([family, QueryFamily::Generic(GenericFamily::SansSerif)]);
        query.set_attributes(Attributes::new(
            FontWidth::NORMAL,
            FontStyle::Normal,
            weight,
        ));
        let font = query.first_available_font()?;
        let axes = font.synthesis.variation_settings().iter();
        Some(FontFile {
            axes: axes.map(|(tag, at)| (tag.to_be_bytes(), *at)).collect(),
            index: font.index,
            data: font.blob.into_raw_parts().0,
        })
    }
}

#[cfg(test)]
mod tests;
