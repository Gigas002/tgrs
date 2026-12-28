//! `theme.toml`: the look and the layout of every frontend, laid over the built-in Night
//! theme. The TUI's own sections (`[ui]`, `[highlight]`) are read by the TUI.

mod reader;

use std::path::Path;

use tgrs_assets::Tokens;

use crate::config::{ConfigError, read_toml};
use reader::Reader;

#[cfg(test)]
mod tests;

/// The theme file's name, in tgrs's config directory.
pub const FILE_NAME: &str = "theme.toml";

/// Sections that only the TUI reads.
const TUI_SECTIONS: [&str; 2] = ["ui", "highlight"];

/// The largest size a token can have, in logical pixels.
const MAX_SIZE: f32 = 4096.0;

/// How tgrs looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// The colors and sizes.
    pub tokens: Tokens,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            tokens: Tokens::new(14.0, false),
        }
    }
}

/// Loads the theme at `path` with the warnings about skipped entries; a missing file is
/// `Ok(None)`.
pub fn load(path: &Path) -> Result<Option<(Theme, Vec<String>)>, ConfigError> {
    let table: Option<toml::Table> = read_toml(path)?;
    Ok(table.map(|table| parse(&table)))
}

/// The theme of a `theme.toml`'s contents, with a warning for each entry skipped.
pub fn parse(file: &toml::Table) -> (Theme, Vec<String>) {
    let mut reader = Reader::default();
    let mut theme = Theme::default();
    let section = |reader: &mut Reader, name: &str| {
        file.get(name).and_then(|value| reader.table(name, value))
    };
    if let Some(fields) = section(&mut reader, "palette") {
        reader.read_palette(fields);
    }
    if let Some(fields) = section(&mut reader, "colors") {
        read_colors(&mut reader, fields, &mut theme.tokens);
    }
    if let Some(fields) = section(&mut reader, "sizes") {
        read_sizes(&mut reader, fields, &mut theme.tokens);
    }
    for name in file.keys() {
        let known = ["palette", "colors", "sizes"].contains(&name.as_str());
        if !known && !TUI_SECTIONS.contains(&name.as_str()) {
            reader.skip(&format!("[{name}]"), "is unknown");
        }
    }
    (theme, reader.warnings)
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
