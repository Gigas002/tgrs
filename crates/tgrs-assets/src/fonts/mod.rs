//! The fonts of the system that the settings name, and no others: a character none of them
//! has is drawn as an empty box. Names may be generic, as in CSS: `sans-serif`,
//! `monospace` and `emoji` are what the system has for them. The signs tgrs writes itself are
//! always there: they have a small font of their own, [`SIGNS`].

use std::sync::Arc;

use fontique::{
    Attributes, Blob, Collection, CollectionOptions, FamilyId, FontInfo, FontStyle, FontWeight,
    FontWidth, GenericFamily, SourceCache, SourceId,
};

/// A font with the signs tgrs writes that common text fonts lack, such as the ticks of a read
/// message (`assets/fonts/signs.py` draws it).
pub const SIGNS: &[u8] = include_bytes!("../../assets/fonts/signs.ttf");

/// The weights a frontend draws text in.
const WEIGHTS: [FontWeight; 4] = [
    FontWeight::NORMAL,
    FontWeight::MEDIUM,
    FontWeight::SEMI_BOLD,
    FontWeight::BOLD,
];

/// The generic family called `name`, as in CSS; nothing is `sans-serif`.
fn generic(name: &str) -> Option<GenericFamily> {
    match name.trim() {
        "" => Some(GenericFamily::SansSerif),
        name => GenericFamily::parse(name),
    }
}

/// The contents of a font file, mapped into memory.
pub type FontData = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// One font, for toolkits that need to know which of a file's fonts it is.
pub struct FontFile {
    /// The file.
    pub data: FontData,
    /// Which font of the file it is.
    pub index: u32,
    /// Where on a variable font's axes it is, such as `(wght, 700)`.
    pub axes: Vec<([u8; 4], f32)>,
}

/// The font families text is drawn with, the first that has a character first.
pub struct Fonts {
    collection: Collection,
    sources: SourceCache,
    /// The families: of text, of emoji if there is one, and the rest in the order they were
    /// asked for.
    families: Vec<FamilyId>,
    code: Option<FamilyId>,
    emoji: Option<FamilyId>,
    /// The family of [`SIGNS`], after all others.
    signs: Option<FamilyId>,
    /// The families of single elements.
    found: Vec<FamilyId>,
}

impl Fonts {
    /// The fonts called `text` and, for what that lacks, `fallback`. Names the system has
    /// no font for are left out, with a warning in the log; with none left, text gets the
    /// system's `sans-serif`.
    pub fn load(text: &str, fallback: &[String]) -> Self {
        let collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        Self::from_collection(collection, text, fallback)
    }

    fn from_collection(mut collection: Collection, text: &str, fallback: &[String]) -> Self {
        let mut families = Vec::new();
        let (mut code, mut emoji) = (None, None);
        for name in std::iter::once(text).chain(fallback.iter().map(String::as_str)) {
            let family = generic(name);
            let id = match family {
                Some(family) => collection.generic_families(family).next(),
                None => collection.family_id(name.trim()),
            };
            let Some(id) = id else {
                tracing::warn!("no font is called {name:?}");
                continue;
            };
            if family == Some(GenericFamily::Monospace) {
                code = code.or(Some(id));
            }
            if collection
                .generic_families(GenericFamily::Emoji)
                .any(|emoji| emoji == id)
            {
                emoji = emoji.or(Some(id));
            }
            if !families.contains(&id) {
                families.push(id);
            }
        }
        if families.is_empty() {
            families.extend(collection.generic_families(GenericFamily::SansSerif).next());
        }
        // Other fonts have some emoji too, without color
        if let Some(at) = families.iter().skip(1).position(|id| Some(*id) == emoji) {
            families[1..=at + 1].rotate_right(1);
        }
        let signs = collection.register_fonts(Blob::new(Arc::new(SIGNS)), None);
        Self {
            collection,
            sources: SourceCache::default(),
            families,
            code,
            emoji,
            signs: signs.first().map(|(id, _)| *id),
            found: Vec::new(),
        }
    }

    fn name(&mut self, id: Option<FamilyId>) -> Option<String> {
        self.collection.family_name(id?).map(str::to_owned)
    }

    /// The family of text; none on a system without fonts.
    pub fn text(&mut self) -> Option<String> {
        self.name(self.families.first().copied())
    }

    /// The family of code: the one asked for as `monospace`, else that of text.
    pub fn code(&mut self) -> Option<String> {
        self.name(self.code.or(self.families.first().copied()))
    }

    /// The family of emoji, if one was asked for.
    pub fn emoji(&mut self) -> Option<String> {
        self.name(self.emoji)
    }

    fn all(&self) -> Vec<FamilyId> {
        self.families.iter().copied().chain(self.signs).collect()
    }

    /// The families, the first that has a character first: text's, emoji's, the rest, and
    /// that of tgrs's signs.
    pub fn families(&mut self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|id| self.name(Some(id)))
            .collect()
    }

    fn matching(&mut self, id: FamilyId, style: FontStyle, weight: FontWeight) -> Option<FontInfo> {
        let family = self.collection.family(id)?;
        family
            .match_font(FontWidth::NORMAL, style, weight, false)
            .cloned()
    }

    /// What the system calls the family `name`, which may be a generic one; `None`, with a
    /// warning in the log, if it has no such font.
    pub fn find(&mut self, name: &str) -> Option<String> {
        let id = match generic(name) {
            Some(family) => self.collection.generic_families(family).next(),
            None => self.collection.family_id(name.trim()),
        };
        match id {
            Some(id) => self.found.push(id),
            None => tracing::warn!("no font is called {name:?}"),
        }
        self.name(id)
    }

    /// The upright font of the family `name`, bold or not.
    pub fn font(&mut self, name: &str, bold: bool) -> Option<FontFile> {
        let id = self.collection.family_id(name)?;
        let weight = if bold {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        };
        let info = self.matching(id, FontStyle::Normal, weight)?;
        let Attributes { width, style, .. } = Attributes::default();
        let axes = info.synthesis(width, style, weight);
        Some(FontFile {
            axes: axes
                .variation_settings()
                .iter()
                .map(|(tag, at)| (tag.to_be_bytes(), *at))
                .collect(),
            index: info.index(),
            data: info.load(Some(&mut self.sources))?.into_raw_parts().0,
        })
    }

    /// The files of every family, those [`find`](Self::find) found too, in each weight and
    /// slant text is drawn in, for toolkits that sort them out themselves.
    pub fn files(&mut self) -> Vec<FontData> {
        let mut seen: Vec<SourceId> = Vec::new();
        let mut files = Vec::new();
        for id in self.all().into_iter().chain(self.found.clone()) {
            for style in [FontStyle::Normal, FontStyle::Italic] {
                for weight in WEIGHTS {
                    let Some(info) = self.matching(id, style, weight) else {
                        continue;
                    };
                    // A file can have every weight, or several families
                    if seen.contains(&info.source().id()) {
                        continue;
                    }
                    seen.push(info.source().id());
                    if let Some(file) = info.load(Some(&mut self.sources)) {
                        files.push(file.into_raw_parts().0);
                    }
                }
            }
        }
        files
    }
}

#[cfg(test)]
mod tests;
