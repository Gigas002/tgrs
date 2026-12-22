//! The system's fonts, for toolkits that don't know what `sans-serif` is here.

use fontique::{Collection, CollectionOptions, GenericFamily};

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
}

impl Fonts {
    /// Looks up what fonts there are.
    pub fn system() -> Self {
        Self {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: true,
            }),
        }
    }

    /// The font family that `name`, a family or a generic one, is on this system.
    pub fn family(&mut self, name: &str) -> String {
        let id = generic(name).and_then(|family| self.collection.generic_families(family).next());
        id.and_then(|id| self.collection.family_name(id))
            .unwrap_or(name)
            .to_owned()
    }
}

#[cfg(test)]
mod tests;
