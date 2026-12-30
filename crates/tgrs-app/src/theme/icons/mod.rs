//! `[icons]`: other pictures for the icons.

use std::{collections::HashMap, path::Path, sync::Arc};

use tgrs_assets::Icon;

use super::{is_svg, reader::Reader, unreadable};
use crate::utils::expand_tilde;

#[cfg(test)]
mod tests;

/// The largest drawing, in bytes.
const MAX_SVG: u64 = 64 * 1024;

/// `[icons]`: the drawing of each icon.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Icons(HashMap<Icon, Drawing>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Drawing {
    /// That of another icon.
    Of(Icon),
    /// An SVG of the user's.
    Own(Arc<str>),
}

impl Icons {
    /// The SVG of `icon`.
    pub fn svg(&self, icon: Icon) -> &str {
        match self.0.get(&icon) {
            None => icon.svg(),
            Some(Drawing::Of(other)) => other.svg(),
            Some(Drawing::Own(svg)) => svg,
        }
    }

    /// Lays `[icons]` over these. A file's path is from `dir` or, with `~`, from `home`.
    pub(super) fn read(
        &mut self,
        reader: &mut Reader,
        fields: &toml::Table,
        dir: &Path,
        home: &Path,
    ) {
        let named = |name: &str| Icon::ALL.iter().copied().find(|icon| icon.name() == name);
        for (name, value) in fields {
            let entry = format!("[icons] {name}");
            let Some(icon) = named(name) else {
                reader.skip(&entry, "is unknown");
                continue;
            };
            let Some(other) = reader.text(&entry, value) else {
                continue;
            };
            let path = Path::new(&other);
            let drawing = if is_svg(path) {
                read_svg(&dir.join(expand_tilde(path, home))).map(Drawing::Own)
            } else {
                let unknown =
                    || "must be the name of an icon, or the path of an SVG file".to_owned();
                named(&other).map(Drawing::Of).ok_or_else(unknown)
            };
            match drawing {
                Ok(drawing) => {
                    self.0.insert(icon, drawing);
                }
                Err(why) => reader.skip(&entry, &why),
            }
        }
    }
}

/// The drawing at `path`, or why it can't be used.
fn read_svg(path: &Path) -> Result<Arc<str>, String> {
    if let Some(why) = unreadable(path) {
        return Err(why);
    }
    let error = |error| format!("can't be read from {}: {error}", path.display());
    let size = std::fs::metadata(path).map_err(error)?.len();
    if size > MAX_SVG {
        let path = path.display();
        return Err(format!("{path} has {size} bytes, more than {MAX_SVG}"));
    }
    Ok(std::fs::read_to_string(path).map_err(error)?.into())
}
