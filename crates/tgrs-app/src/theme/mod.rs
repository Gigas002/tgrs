//! `theme.toml`: the look and the layout of every frontend, laid over the built-in Night
//! theme. The TUI's own sections (`[ui]`, `[highlight]`) are read by the TUI.

pub mod buttons;
pub mod controls;
pub mod fonts;
pub mod forms;
pub mod motion;
pub mod panels;
pub mod qr;
pub mod reader;
pub mod sign_in;
pub mod watch;

use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use tgrs_assets::{THEMES, Tokens};

use crate::{
    config::{ConfigError, read_toml},
    utils::expand_tilde,
};
use buttons::Buttons;
use controls::Controls;
use fonts::Fonts;
use forms::Forms;
use motion::Motion;
use panels::Panels;
use qr::QrCodes;
use reader::Reader;
use sign_in::SignIn;

#[cfg(test)]
mod tests;

/// The theme file's name, in tgrs's config directory.
pub const FILE_NAME: &str = "theme.toml";

/// Sections that only the TUI reads.
const TUI_SECTIONS: [&str; 2] = ["ui", "highlight"];

/// The sections every frontend reads, or the graphical ones.
const SECTIONS: [&str; 13] = [
    "palette",
    "colors",
    "sizes",
    "fonts",
    "controls",
    "sign_in",
    "forms",
    "qr",
    "motion",
    "background",
    "chat",
    "buttons",
    "panels",
];

/// The name of the look that needs no base.
const OWN: &str = "tgrs";

/// What `base` can name, but for [`OWN`].
static BASES: LazyLock<Vec<(&str, toml::Table)>> = LazyLock::new(|| {
    let read = |(name, theme): (&'static str, &str)| {
        let theme = theme.parse().expect("the built-in themes are tested");
        (name, theme)
    };
    THEMES.into_iter().map(read).collect()
});

/// The size of a message's text, in logical pixels.
const FONT_SIZE: f32 = 14.0;

/// The largest size a token can have, in logical pixels.
const MAX_SIZE: f32 = 4096.0;

/// The widest and the highest a picture can be: what every graphics card takes.
#[cfg(feature = "media-preview")]
const MAX_PICTURE: u32 = 8192;

/// How tgrs looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// The colors and sizes.
    pub tokens: Tokens,
    /// The font of each element.
    pub fonts: Fonts,
    /// The look of each kind of control.
    pub controls: Controls,
    /// The screens to sign in with.
    pub sign_in: SignIn,
    /// The picture instead of tgrs's mark.
    pub logo: Option<PathBuf>,
    /// The text boxes of forms.
    pub forms: Forms,
    /// The QR codes.
    pub qr: QrCodes,
    /// What moves.
    pub motion: Motion,
    /// Behind the messages.
    pub background: Background,
    /// What the chats show.
    pub chat: Chat,
    /// The buttons a panel can have.
    pub buttons: Buttons,
    /// Where the panels are, and what is on them.
    pub panels: Panels,
}

/// `[background]`: the picture behind the messages.
#[derive(Debug, Clone, PartialEq)]
pub struct Background {
    /// The picture; `None` for only the color `surface.bg`.
    pub image: Option<PathBuf>,
    /// How it fills the space.
    pub fit: Fit,
    /// How much of it is seen over the color, from 0 to 1.
    pub opacity: f32,
}

/// How a picture fills a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// All of the space, cutting off what is too much.
    Cover,
    /// All of the picture is seen.
    Contain,
    /// All of the space, distorted.
    Stretch,
    /// As big as it is, again and again.
    Tile,
    /// As big as it is, in the middle.
    Center,
}

const FITS: [(&str, Fit); 5] = [
    ("cover", Fit::Cover),
    ("contain", Fit::Contain),
    ("stretch", Fit::Stretch),
    ("tile", Fit::Tile),
    ("center", Fit::Center),
];

/// `[chat]`: what the chats show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chat {
    /// Pictures of people and chats.
    pub avatars: bool,
    /// Less space around things.
    pub compact: bool,
    /// The widest a picture in a message gets, in logical pixels.
    pub media_max_width: f32,
    /// Subtle tails / sharpened corner on the last bubble of a group.
    pub bubble_tails: bool,
    /// Consecutive messages from one sender within this many seconds group together (0 = off).
    pub group_window_secs: i32,
}

impl Default for Theme {
    fn default() -> Self {
        let tokens = Tokens::new(FONT_SIZE, false);
        let buttons = Buttons::default();
        Self {
            fonts: Fonts::new(&tokens),
            controls: Controls::default(),
            sign_in: SignIn::default(),
            logo: None,
            forms: Forms::default(),
            qr: QrCodes::default(),
            motion: Motion::default(),
            background: Background {
                image: None,
                fit: Fit::Cover,
                opacity: 1.0,
            },
            chat: Chat {
                avatars: true,
                compact: false,
                media_max_width: 340.0,
                bubble_tails: true,
                group_window_secs: 600,
            },
            panels: Panels::new(&buttons),
            buttons,
            tokens,
        }
    }
}

/// Loads the theme at `path` with the warnings about skipped entries; a missing file is
/// `Ok(None)`. `~` in the file is `home`.
pub fn load(path: &Path, home: &Path) -> Result<Option<(Theme, Vec<String>)>, ConfigError> {
    let table: Option<toml::Table> = read_toml(path)?;
    let dir = path.parent().unwrap_or(Path::new(""));
    Ok(table.map(|table| parse(&table, dir, home)))
}

/// The theme of a `theme.toml`'s contents, with a warning for each entry skipped. Paths in
/// it are relative to `dir`, and `~` is `home`.
///
/// Its `base` is read first, entry by entry like the file itself: what the file doesn't
/// say, or says wrong, is as the base has it.
pub fn parse(file: &toml::Table, dir: &Path, home: &Path) -> (Theme, Vec<String>) {
    let mut reader = Reader::default();
    let mut theme = Theme::default();
    let base = file.get("base").and_then(|name| {
        let own = std::iter::once((OWN, None));
        let bases = BASES.iter().map(|(name, table)| (*name, Some(table)));
        reader.choice("base", name, &own.chain(bases).collect::<Vec<_>>())?
    });
    let layers: Vec<&toml::Table> = base.into_iter().chain([file]).collect();
    let section = |reader: &mut Reader, name: &str| -> Vec<&toml::Table> {
        let values = layers.iter().filter_map(|layer| layer.get(name));
        values
            .filter_map(|value| reader.table(name, value))
            .collect()
    };
    for fields in section(&mut reader, "palette") {
        reader.read_palette(fields);
    }
    for fields in section(&mut reader, "chat") {
        theme.chat.read(&mut reader, fields);
    }
    let fonts = section(&mut reader, "fonts");
    let mut size = FONT_SIZE;
    for fields in &fonts {
        size = Fonts::read_size(&mut reader, fields).unwrap_or(size);
    }
    theme.tokens = Tokens::new(size, theme.chat.compact);
    for fields in section(&mut reader, "colors") {
        read_colors(&mut reader, fields, &mut theme.tokens);
    }
    for fields in section(&mut reader, "sizes") {
        read_sizes(&mut reader, fields, &mut theme.tokens);
    }
    theme.fonts = Fonts::new(&theme.tokens);
    for fields in fonts {
        theme.fonts.read(&mut reader, fields);
    }
    for fields in section(&mut reader, "controls") {
        theme.controls.read(&mut reader, fields, &theme.tokens);
    }
    for fields in section(&mut reader, "sign_in") {
        theme.sign_in.read(&mut reader, fields);
        let logo = fields.get("logo").and_then(|value| {
            let unusable = |path: &Path| {
                if is_svg(path) {
                    unreadable(path)
                } else {
                    unusable(path)
                }
            };
            read_path(&mut reader, "[sign_in] logo", value, dir, home, unusable)
        });
        theme.logo = logo.or(theme.logo);
    }
    for fields in section(&mut reader, "forms") {
        theme.forms.read(&mut reader, fields);
    }
    for fields in section(&mut reader, "qr") {
        theme.qr.read(&mut reader, fields);
    }
    for fields in section(&mut reader, "motion") {
        theme.motion.read(&mut reader, fields);
    }
    for fields in section(&mut reader, "background") {
        theme.background.read(&mut reader, fields, dir, home);
    }
    for fields in section(&mut reader, "buttons") {
        theme.buttons.read(&mut reader, fields);
    }
    theme.panels = Panels::new(&theme.buttons);
    for fields in section(&mut reader, "panels") {
        theme.panels.read(&mut reader, fields, &theme.buttons);
    }
    for name in file.keys().map(String::as_str) {
        if name != "base" && !SECTIONS.contains(&name) && !TUI_SECTIONS.contains(&name) {
            reader.skip(&format!("[{name}]"), "is unknown");
        }
    }
    (theme, reader.warnings)
}

impl Chat {
    fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[chat] {name}");
            match name.as_str() {
                "avatars" => self.avatars = reader.flag(&entry, value).unwrap_or(self.avatars),
                "compact" => self.compact = reader.flag(&entry, value).unwrap_or(self.compact),
                "media_max_width" => {
                    let width = reader.number(&entry, value, 120.0, MAX_SIZE);
                    self.media_max_width = width.unwrap_or(self.media_max_width);
                }
                "bubble_tails" => {
                    self.bubble_tails = reader.flag(&entry, value).unwrap_or(self.bubble_tails);
                }
                "group_window_secs" => match value.as_integer().and_then(|n| i32::try_from(n).ok())
                {
                    Some(secs) if (0..=3600).contains(&secs) => self.group_window_secs = secs,
                    _ => reader.skip(&entry, "must be a whole number from 0 to 3600"),
                },
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}

/// The path `value` holds, from `dir` or, with `~`, from `home`; skipped if there is a reason
/// why what is there is `unusable`.
fn read_path(
    reader: &mut Reader,
    entry: &str,
    value: &toml::Value,
    dir: &Path,
    home: &Path,
    unusable: impl Fn(&Path) -> Option<String>,
) -> Option<PathBuf> {
    let path = reader.text(entry, value)?;
    let path = dir.join(expand_tilde(Path::new(&path), home));
    match unusable(&path) {
        None => Some(path),
        Some(why) => {
            reader.skip(entry, &why);
            None
        }
    }
}

/// Whether `path` is that of a drawing, by its name.
fn is_svg(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

/// Why nothing can be read from `path`, if so.
fn unreadable(path: &Path) -> Option<String> {
    match std::fs::metadata(path) {
        Err(error) => Some(format!("can't be read from {}: {error}", path.display())),
        Ok(meta) if !meta.is_file() => Some(format!("{} is not a regular file", path.display())),
        Ok(_) => None,
    }
}

/// Why the picture at `path` can't be drawn, if so.
#[cfg(feature = "media-preview")]
fn unusable(path: &Path) -> Option<String> {
    let unreadable = unreadable(path);
    if unreadable.is_some() {
        return unreadable;
    }
    let size = image::ImageReader::open(path)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(image::ImageError::IoError)
        .and_then(image::ImageReader::into_dimensions);
    match size {
        Err(error) => Some(format!("can't be read from {}: {error}", path.display())),
        Ok((width, height)) if width.max(height) > MAX_PICTURE => Some(format!(
            "has {width}x{height} pixels, more than {MAX_PICTURE}x{MAX_PICTURE}"
        )),
        Ok(_) => None,
    }
}

#[cfg(not(feature = "media-preview"))]
fn unusable(_: &Path) -> Option<String> {
    Some("needs tgrs built with its media-preview feature".to_owned())
}

impl Background {
    fn read(&mut self, reader: &mut Reader, fields: &toml::Table, dir: &Path, home: &Path) {
        for (name, value) in fields {
            let entry = format!("[background] {name}");
            match name.as_str() {
                "image" => {
                    let image = read_path(reader, &entry, value, dir, home, unusable);
                    self.image = image.or(self.image.take());
                }
                "fit" => self.fit = reader.choice(&entry, value, &FITS).unwrap_or(self.fit),
                "opacity" => {
                    let opacity = reader.number(&entry, value, 0.0, 1.0);
                    self.opacity = opacity.unwrap_or(self.opacity);
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}

fn read_colors(reader: &mut Reader, fields: &toml::Table, tokens: &mut Tokens) {
    for (name, value) in fields {
        let entry = format!("[colors] {name}");
        if tokens.find_color(name).is_none() {
            reader.skip(&entry, "is unknown");
        } else if let Some(color) = reader.color(&entry, value, None) {
            tokens.set_color(name, color);
        }
    }
}

fn read_sizes(reader: &mut Reader, fields: &toml::Table, tokens: &mut Tokens) {
    for (name, value) in fields {
        let entry = format!("[sizes] {name}");
        if tokens.find_size(name).is_none() {
            reader.skip(&entry, "is unknown");
        } else if let Some(size) = reader.number(&entry, value, 0.0, MAX_SIZE) {
            tokens.set_size(name, size);
        }
    }
}
