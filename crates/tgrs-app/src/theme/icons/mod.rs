//! `[icons]`: other pictures for the icons.

use std::{
    borrow::Cow,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use tgrs_assets::Icon;

use super::{is_svg, reader::Reader, unreadable};
use crate::utils::expand_tilde;

#[cfg(test)]
mod tests;

/// The largest drawing, in bytes.
const MAX_SVG: u64 = 64 * 1024;

/// `[icons]`: the drawing of each icon.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Icons {
    /// Directory scanned for `<name>.svg` drop-ins, if set.
    pub dir: Option<PathBuf>,
    /// The icons drawn in another way.
    drawings: HashMap<Icon, Drawing>,
    /// `own`: in menus and drawers each thing has an icon of its own; without it, some share
    /// one ([`shared`]).
    pub own: bool,
    /// `line_width`: how wide the lines of the other icons are, in one 24 wide; as drawn if
    /// `None`.
    line_width: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Drawing {
    /// That of another icon.
    Of(Icon),
    /// An SVG of the user's.
    Own(Arc<str>),
}

impl Icons {
    /// The SVG of `icon`.
    pub fn svg(&self, icon: Icon) -> Cow<'_, str> {
        match (self.drawings.get(&icon), self.line_width) {
            (Some(Drawing::Of(other)), _) => Cow::Borrowed(other.svg()),
            (Some(Drawing::Own(svg)), _) => Cow::Borrowed(svg),
            (None, Some(width)) => with_lines(icon.svg(), width),
            (None, None) => Cow::Borrowed(icon.svg()),
        }
    }

    /// Lays `[icons]` over these. A file's path is from `dir` or, with `~`, from `home`.
    ///
    /// `dir` is scanned before explicit icon keys so per-icon entries always win regardless of
    /// TOML key order.
    pub(super) fn read(
        &mut self,
        reader: &mut Reader,
        fields: &toml::Table,
        dir: &Path,
        home: &Path,
    ) {
        if let Some(value) = fields.get("dir")
            && let Some(raw) = reader.text("[icons] dir", value)
        {
            let icon_dir = dir.join(expand_tilde(Path::new(&raw), home));
            if icon_dir.is_dir() {
                self.dir = Some(icon_dir.clone());
                for &icon in Icon::ALL {
                    let candidate = icon_dir.join(format!("{}.svg", icon.name()));
                    if candidate.exists() {
                        match read_svg(&candidate) {
                            Ok(svg) => {
                                self.drawings.insert(icon, Drawing::Own(svg));
                            }
                            Err(why) => {
                                reader.skip(&format!("[icons] dir ({}.svg)", icon.name()), &why);
                            }
                        }
                    }
                }
            } else {
                reader.skip(
                    "[icons] dir",
                    &format!("{} is not a directory", icon_dir.display()),
                );
            }
        }

        let named = |name: &str| Icon::ALL.iter().copied().find(|icon| icon.name() == name);
        for (name, value) in fields {
            let entry = format!("[icons] {name}");
            match name.as_str() {
                "dir" => continue,
                "own" => {
                    self.own = reader.flag(&entry, value).unwrap_or(self.own);
                    continue;
                }
                "line_width" => {
                    let width = reader.number(&entry, value, 0.5, 4.0);
                    self.line_width = width.or(self.line_width);
                    continue;
                }
                _ => {}
            }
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
                    self.drawings.insert(icon, drawing);
                }
                Err(why) => reader.skip(&entry, &why),
            }
        }
    }
}

/// The icon that stands for the thing of `icon` as long as not each has its own.
pub const fn shared(icon: Icon) -> Icon {
    match icon {
        Icon::Reply | Icon::Quote | Icon::Jump | Icon::Schedule => Icon::Return,
        Icon::Copy | Icon::Code => Icon::Paste,
        Icon::Replace => Icon::Attach,
        Icon::Photo | Icon::Username | Icon::Globe => Icon::Link,
        Icon::Folder => Icon::FolderAll,
        Icon::Members => Icon::FolderGroups,
        Icon::PinnedList => Icon::Menu,
        Icon::Select => Icon::Check,
        Icon::About | Icon::Report | Icon::Calendar | Icon::Keyboard => Icon::Info,
        Icon::Unpin | Icon::MoveUp | Icon::MoveDown | Icon::Saved | Icon::Stash => Icon::Pin,
        Icon::Profile | Icon::Contacts | Icon::AddContact | Icon::Chat => Icon::FolderPersonal,
        Icon::Delete | Icon::Leave | Icon::Clear => Icon::Close,
        Icon::MuteFor => Icon::BellOff,
        Icon::Read | Icon::Unread => Icon::CheckDouble,
        Icon::Timer => Icon::Lock,
        Icon::Settings | Icon::Advanced => Icon::More,
        Icon::Birthday | Icon::Palette => Icon::Edit,
        Icon::Question => Icon::Topics,
        Icon::Devices => Icon::Online,
        Icon::Archive | Icon::Storage => Icon::FolderArchive,
        other => other,
    }
}

/// `svg` with the lines it is drawn in `width` wide; one of areas is as it was.
fn with_lines(svg: &str, width: f32) -> Cow<'_, str> {
    const ATTRIBUTE: &str = "stroke-width=\"";
    let place = svg.find(ATTRIBUTE).and_then(|at| {
        let start = at + ATTRIBUTE.len();
        Some(start..start + svg[start..].find('"')?)
    });
    match place {
        Some(place) => format!("{}{width}{}", &svg[..place.start], &svg[place.end..]).into(),
        None => Cow::Borrowed(svg),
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
