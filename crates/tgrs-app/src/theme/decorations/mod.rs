//! `[[decorations]]`: static or animated pictures laid behind or over panes, never taking
//! pointer input.

use std::{
    fs::File,
    io::Read as _,
    path::{Path, PathBuf},
};

use super::{FITS, Fit, MAX_SIZE, reader::Reader, unreadable, unusable};
use crate::utils::expand_tilde;

#[cfg(test)]
mod tests;

/// Maximum number of `[[decorations]]` entries read from a single theme.
pub const MAX_DECORATIONS: usize = 16;

/// Maximum size of a `.tgs` / `.webm` / `.mp4` animated decoration file (16 MiB).
#[cfg(feature = "playback")]
const MAX_ANIMATED_BYTES: u64 = 16 * 1024 * 1024;

/// Which pane a decoration is placed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    /// The open chat's timeline area.
    Chat,
    /// The chats sidebar pane.
    Chats,
    /// The folders rail pane.
    Folders,
    /// The whole application window.
    Window,
}

const TARGETS: [(&str, Target); 4] = [
    ("chat", Target::Chat),
    ("chats", Target::Chats),
    ("folders", Target::Folders),
    ("window", Target::Window),
];

/// Whether a decoration sits behind or over its pane's contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layer {
    /// Drawn behind the pane's content (over the pane background).
    Behind,
    /// Drawn over the pane's content as a click-through overlay.
    Above,
}

const LAYERS: [(&str, Layer); 2] = [("behind", Layer::Behind), ("above", Layer::Above)];

/// Where inside its target pane a decoration sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Anchor {
    /// Upper-left corner.
    TopLeft,
    /// Upper-right corner.
    TopRight,
    /// Lower-left corner.
    BottomLeft,
    /// Lower-right corner.
    BottomRight,
    /// Centered horizontally and vertically.
    Center,
    /// Stretches across the entire target pane (ideal for tiled scanlines or vignettes).
    Fill,
}

const ANCHORS: [(&str, Anchor); 6] = [
    ("top-left", Anchor::TopLeft),
    ("top-right", Anchor::TopRight),
    ("bottom-left", Anchor::BottomLeft),
    ("bottom-right", Anchor::BottomRight),
    ("center", Anchor::Center),
    ("fill", Anchor::Fill),
];

/// One `[[decorations]]` entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoration {
    /// Validated path to the image or animation (`.png`, `.jpg`, `.webp`, `.gif`, `.tgs`,
    /// `.webm`, `.mp4`).
    pub image: PathBuf,
    /// Whether the file's header matches a moving format handled by `tgrs_app::player`
    /// (`.gif`, `.tgs`, `.webm`, `.mp4`).
    pub animated: bool,
    /// Which pane it attaches to.
    pub target: Target,
    /// Behind or above the pane's contents.
    pub layer: Layer,
    /// Where in the pane it sits.
    pub anchor: Anchor,
    /// How the image fills its box.
    pub fit: Fit,
    /// Optional explicit `[width, height]` in logical pixels; `None` uses the image's natural
    /// size (or full pane bounds when `anchor == Anchor::Fill`).
    pub size: Option<[f32; 2]>,
    /// Logical pixel offset `[x, y]` applied from the anchor edge.
    pub offset: [f32; 2],
    /// Opacity from `0.0` to `1.0`.
    pub opacity: f32,
}

/// Reads `[[decorations]]` from `value`, replacing `out` with the valid entries of this layer.
pub(super) fn read(
    reader: &mut Reader,
    value: &toml::Value,
    dir: &Path,
    home: &Path,
    out: &mut Vec<Decoration>,
) {
    let Some(items) = value.as_array() else {
        reader.skip("[[decorations]]", "must be a list of tables");
        return;
    };
    out.clear();
    for (index, item) in items.iter().enumerate() {
        let label = format!("[[decorations]][{index}]");
        if out.len() >= MAX_DECORATIONS {
            reader.skip(
                &label,
                &format!("exceeds the maximum of {MAX_DECORATIONS} decorations"),
            );
            continue;
        }
        let Some(fields) = item.as_table() else {
            reader.skip(&label, "must be a table");
            continue;
        };
        if let Some(decoration) = read_one(reader, &label, fields, dir, home) {
            out.push(decoration);
        }
    }
}

/// Whether the file's magic header is a format `tgrs_app::player` plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Magic {
    Gif,
    PlayerOnly,
    Other,
}

fn sniff_magic(path: &Path) -> Magic {
    let mut start = [0u8; 8];
    let Ok(mut file) = File::open(path) else {
        return Magic::Other;
    };
    if file.read_exact(&mut start).is_err() {
        return Magic::Other;
    }
    match &start {
        [b'G', b'I', b'F', b'8', ..] => Magic::Gif,
        [0x1f, 0x8b, ..] | [_, _, _, _, b'f', b't', b'y', b'p'] | [0x1a, 0x45, 0xdf, 0xa3, ..] => {
            Magic::PlayerOnly
        }
        _ => Magic::Other,
    }
}

fn validate_decoration(path: &Path) -> Result<bool, String> {
    if let Some(why) = unreadable(path) {
        return Err(why);
    }
    match sniff_magic(path) {
        Magic::Gif => match unusable(path) {
            None => Ok(true),
            Some(why) => Err(why),
        },
        Magic::PlayerOnly => {
            #[cfg(not(feature = "playback"))]
            {
                Err("needs tgrs built with its playback feature".to_owned())
            }
            #[cfg(feature = "playback")]
            {
                let size = std::fs::metadata(path)
                    .map_err(|error| format!("can't be read from {}: {error}", path.display()))?
                    .len();
                if size == 0 {
                    return Err(format!("{} is empty", path.display()));
                }
                if size > MAX_ANIMATED_BYTES {
                    return Err(format!(
                        "{} is {} bytes, more than the {} byte limit",
                        path.display(),
                        size,
                        MAX_ANIMATED_BYTES
                    ));
                }
                Ok(true)
            }
        }
        Magic::Other => match unusable(path) {
            None => Ok(false),
            Some(why) => Err(why),
        },
    }
}

fn read_one(
    reader: &mut Reader,
    label: &str,
    fields: &toml::Table,
    dir: &Path,
    home: &Path,
) -> Option<Decoration> {
    let mut image = None;
    let mut animated = false;
    let mut target = Target::Chat;
    let mut layer = Layer::Behind;
    let mut anchor = Anchor::BottomRight;
    let mut fit = Fit::Contain;
    let mut size = None;
    let mut offset = [0.0, 0.0];
    let mut opacity = 1.0;

    for (name, value) in fields {
        let entry = format!("{label} {name}");
        match name.as_str() {
            "image" => {
                if let Some(raw) = reader.text(&entry, value) {
                    let path = dir.join(expand_tilde(Path::new(&raw), home));
                    match validate_decoration(&path) {
                        Ok(is_animated) => {
                            image = Some(path);
                            animated = is_animated;
                        }
                        Err(why) => reader.skip(&entry, &why),
                    }
                }
            }
            "target" => target = reader.choice(&entry, value, &TARGETS).unwrap_or(target),
            "layer" => layer = reader.choice(&entry, value, &LAYERS).unwrap_or(layer),
            "anchor" => anchor = reader.choice(&entry, value, &ANCHORS).unwrap_or(anchor),
            "fit" => fit = reader.choice(&entry, value, &FITS).unwrap_or(fit),
            "size" => size = read_size(reader, &entry, value).or(size),
            "offset" => offset = read_offset(reader, &entry, value).unwrap_or(offset),
            "opacity" => opacity = reader.number(&entry, value, 0.0, 1.0).unwrap_or(opacity),
            _ => reader.skip(&entry, "is unknown"),
        }
    }

    let Some(image) = image else {
        if !fields.contains_key("image") {
            reader.skip(label, "must set image");
        }
        return None;
    };

    Some(Decoration {
        image,
        animated,
        target,
        layer,
        anchor,
        fit,
        size,
        offset,
        opacity,
    })
}

fn read_size(reader: &mut Reader, entry: &str, value: &toml::Value) -> Option<[f32; 2]> {
    if let Some(arr) = value.as_array() {
        let [w, h] = arr.as_slice() else {
            reader.skip(
                entry,
                &format!("must be a number or [width, height] from 1 to {MAX_SIZE}"),
            );
            return None;
        };
        let to_f32 = |v: &toml::Value| {
            v.as_float()
                .or_else(|| v.as_integer().map(|n| n as f64))
                .map(|n| n as f32)
                .filter(|n| (1.0..=MAX_SIZE).contains(n))
        };
        match (to_f32(w), to_f32(h)) {
            (Some(w), Some(h)) => Some([w, h]),
            _ => {
                reader.skip(
                    entry,
                    &format!("must be a number or [width, height] from 1 to {MAX_SIZE}"),
                );
                None
            }
        }
    } else {
        reader
            .number(entry, value, 1.0, MAX_SIZE)
            .map(|side| [side, side])
    }
}

fn read_offset(reader: &mut Reader, entry: &str, value: &toml::Value) -> Option<[f32; 2]> {
    let Some(arr) = value.as_array() else {
        reader.skip(
            entry,
            &format!("must be [x, y] with numbers from -{MAX_SIZE} to {MAX_SIZE}"),
        );
        return None;
    };
    let [x, y] = arr.as_slice() else {
        reader.skip(
            entry,
            &format!("must be [x, y] with numbers from -{MAX_SIZE} to {MAX_SIZE}"),
        );
        return None;
    };
    let to_f32 = |v: &toml::Value| {
        v.as_float()
            .or_else(|| v.as_integer().map(|n| n as f64))
            .map(|n| n as f32)
            .filter(|n| (-MAX_SIZE..=MAX_SIZE).contains(n))
    };
    match (to_f32(x), to_f32(y)) {
        (Some(x), Some(y)) => Some([x, y]),
        _ => {
            reader.skip(
                entry,
                &format!("must be [x, y] with numbers from -{MAX_SIZE} to {MAX_SIZE}"),
            );
            None
        }
    }
}
