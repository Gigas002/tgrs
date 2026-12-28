//! `theme.toml`: Highlight Group overrides, border shapes and the selection
//! marker. Every group and field is optional; built-in defaults follow the
//! terminal's own colors.
//!
//! Invalid leaves are skipped with a warning instead of failing, so one typo
//! doesn't keep tgrs from starting.

use std::{collections::BTreeMap, path::Path};

use unicode_width::UnicodeWidthStr;

use super::{ConfigError, read_toml};
pub use layout::{Listed, Pane, Panes, TitleBar};
use tgrs_app::theme::reader::Reader;
pub use tgrs_ratatui_ui::tokens::groups::{BorderSurface, HighlightGroup};

mod layout;

/// The theme file's name, in tgrs's config directory.
pub const FILE_NAME: &str = "theme.toml";

/// Validated contents of `theme.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThemeFile {
    highlights: BTreeMap<HighlightGroup, HighlightOptions>,
    border_shapes: BorderShapeOptions,
    selection_marker: Option<String>,
    panes: Panes,
    title_bar: TitleBar,
    status_bar: Listed,
}

impl Default for ThemeFile {
    fn default() -> Self {
        Self {
            highlights: BTreeMap::new(),
            border_shapes: BorderShapeOptions::default(),
            selection_marker: None,
            panes: Panes::default(),
            title_bar: TitleBar::default(),
            status_bar: Listed::status(),
        }
    }
}

impl ThemeFile {
    /// `[highlight.<Group>]`: the groups the file sets.
    pub fn highlights(&self) -> &BTreeMap<HighlightGroup, HighlightOptions> {
        &self.highlights
    }

    /// `[ui.border]`.
    pub const fn border_shapes(&self) -> &BorderShapeOptions {
        &self.border_shapes
    }

    /// `[ui].selection_marker`: what marks the selected row.
    pub fn selection_marker(&self) -> Option<&str> {
        self.selection_marker.as_deref()
    }

    /// `[ui.panes]`.
    pub const fn panes(&self) -> &Panes {
        &self.panes
    }

    /// `[ui.title_bar]`.
    pub const fn title_bar(&self) -> &TitleBar {
        &self.title_bar
    }

    /// `[ui.status_bar]`.
    pub const fn status_bar(&self) -> &Listed {
        &self.status_bar
    }

    fn highlight_mut(&mut self, group: HighlightGroup) -> &mut HighlightOptions {
        self.highlights.entry(group).or_default()
    }
}

/// Loads a `theme.toml` file with the warnings about skipped entries;
/// a missing file is `Ok(None)`.
pub fn load(path: &Path) -> Result<Option<(ThemeFile, Vec<String>)>, ConfigError> {
    let table: Option<toml::Table> = read_toml(path)?;
    Ok(table.map(|table| parse(&table)))
}

/// Parses `theme.toml` contents, collecting a warning per skipped entry.
pub fn parse(table: &toml::Table) -> (ThemeFile, Vec<String>) {
    let mut parser = Parser::default();
    if let Some(palette) = table.get("palette").and_then(toml::Value::as_table) {
        parser.reader.read_palette(palette);
        // `tgrs_app::theme` tells what is wrong in it
        parser.reader.warnings.clear();
    }
    for (section, value) in table {
        match (section.as_str(), value.as_table()) {
            ("highlight", Some(groups)) => parser.parse_highlights(groups),
            ("ui", Some(ui)) => parser.parse_ui(ui),
            ("highlight" | "ui", None) => parser
                .warnings
                .push(format!("[{section}] must be a table and was ignored")),
            // `tgrs_app::theme` reads the others, and tells which are unknown
            _ => {}
        }
    }
    parser.warnings.append(&mut parser.reader.warnings);
    (parser.theme, parser.warnings)
}

/// `[ui.border]`: a default shape and per-surface overrides.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BorderShapeOptions {
    /// `default`: the shape of every surface without its own.
    pub default: Option<BorderShape>,
    surfaces: [Option<BorderShape>; BorderSurface::COUNT],
}

impl BorderShapeOptions {
    /// The shape set for `surface`.
    pub const fn get(&self, surface: BorderSurface) -> Option<BorderShape> {
        self.surfaces[surface as usize]
    }

    /// Sets the shape of `surface`.
    pub fn set(&mut self, surface: BorderSurface, shape: BorderShape) {
        self.surfaces[surface as usize] = Some(shape);
    }
}

/// A border's shape: ratatui's border sets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BorderShape {
    /// `plain`.
    Plain,
    /// `rounded`.
    Rounded,
    /// `double`.
    Double,
    /// `thick`.
    Thick,
    /// `light_double_dashed`.
    LightDoubleDashed,
    /// `heavy_double_dashed`.
    HeavyDoubleDashed,
    /// `light_triple_dashed`.
    LightTripleDashed,
    /// `heavy_triple_dashed`.
    HeavyTripleDashed,
    /// `light_quadruple_dashed`.
    LightQuadrupleDashed,
    /// `heavy_quadruple_dashed`.
    HeavyQuadrupleDashed,
    /// `quadrant_inside`.
    QuadrantInside,
    /// `quadrant_outside`.
    QuadrantOutside,
}

impl BorderShape {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "plain" => Some(Self::Plain),
            "rounded" => Some(Self::Rounded),
            "double" => Some(Self::Double),
            "thick" => Some(Self::Thick),
            "light_double_dashed" => Some(Self::LightDoubleDashed),
            "heavy_double_dashed" => Some(Self::HeavyDoubleDashed),
            "light_triple_dashed" => Some(Self::LightTripleDashed),
            "heavy_triple_dashed" => Some(Self::HeavyTripleDashed),
            "light_quadruple_dashed" => Some(Self::LightQuadrupleDashed),
            "heavy_quadruple_dashed" => Some(Self::HeavyQuadrupleDashed),
            "quadrant_inside" => Some(Self::QuadrantInside),
            "quadrant_outside" => Some(Self::QuadrantOutside),
            _ => None,
        }
    }
}

/// `[highlight.<Group>]`: fields left unset are inherited.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HighlightOptions {
    /// `link`: the group this one inherits from.
    pub link: Option<HighlightLink>,
    /// Text colour: `terminal_default`, an ANSI colour name or `#RRGGBB`, also for a name
    /// of `[palette]`.
    pub foreground: Option<String>,
    /// Background colour, as `foreground`.
    pub background: Option<String>,
    /// Bold text.
    pub bold: Option<bool>,
    /// Italic text.
    pub italic: Option<bool>,
    /// Dim text.
    pub dim: Option<bool>,
    /// Underlined text.
    pub underline: Option<bool>,
    /// Struck-through text.
    pub strikethrough: Option<bool>,
}

/// What a group inherits from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HighlightLink {
    /// `link = "<Group>"`: this group.
    Inherit(HighlightGroup),
    /// `link = "none"`: stop inheriting from the built-in parent.
    Detached,
}

#[derive(Default)]
struct Parser {
    theme: ThemeFile,
    warnings: Vec<String>,
    reader: Reader,
}

impl Parser {
    fn parse_ui(&mut self, ui: &toml::Table) {
        for (section, value) in ui {
            match (section.as_str(), value.as_table()) {
                ("border", Some(fields)) => self.parse_border_shapes(fields),
                ("indicator", Some(fields)) => self.parse_indicators(fields),
                ("panes", Some(fields)) => self.theme.panes.read(&mut self.reader, fields),
                ("title_bar", Some(fields)) => {
                    self.theme.title_bar.read(&mut self.reader, fields);
                }
                ("status_bar", Some(fields)) => {
                    self.theme.status_bar.read_status(&mut self.reader, fields);
                }
                _ => self
                    .warnings
                    .push(format!("[ui.{section}] is unknown and was ignored")),
            }
        }
    }

    fn parse_indicators(&mut self, fields: &toml::Table) {
        for (field, value) in fields {
            if field != "selection" {
                self.warnings
                    .push(format!("[ui.indicator] {field} is unknown and was ignored"));
                continue;
            }
            let Some(raw) = value.as_str() else {
                self.warnings
                    .push("[ui.indicator] selection must be a string and was ignored".to_owned());
                continue;
            };
            if raw.contains(['\n', '\r']) {
                self.warnings.push(
                    "[ui.indicator] selection must be a single line and was ignored".to_owned(),
                );
                continue;
            }
            if raw.width() == 0 {
                self.warnings.push(
                    "[ui.indicator] selection must have non-zero display width and was ignored"
                        .to_owned(),
                );
                continue;
            }
            self.theme.selection_marker = Some(raw.to_owned());
        }
    }

    fn parse_border_shapes(&mut self, fields: &toml::Table) {
        for (field, value) in fields {
            let surface = if field == "default" {
                None
            } else {
                match BorderSurface::from_name(field) {
                    Some(surface) => Some(surface),
                    None => {
                        self.warnings
                            .push(format!("[ui.border] {field} is unknown and was ignored"));
                        continue;
                    }
                }
            };
            let Some(raw) = value.as_str() else {
                self.warnings.push(format!(
                    "[ui.border] {field} must be a string and was ignored"
                ));
                continue;
            };
            let Some(shape) = BorderShape::from_name(raw) else {
                self.warnings.push(format!(
                    "[ui.border] {field} = \"{raw}\" is not a supported border shape and was ignored"
                ));
                continue;
            };
            match surface {
                Some(surface) => self.theme.border_shapes.set(surface, shape),
                None => self.theme.border_shapes.default = Some(shape),
            }
        }
    }

    fn parse_highlights(&mut self, table: &toml::Table) {
        for (name, value) in table {
            let Some(group) = HighlightGroup::from_name(name) else {
                self.warnings
                    .push(format!("[highlight] {name} is unknown and was ignored"));
                continue;
            };
            let Some(fields) = value.as_table() else {
                self.warnings.push(format!(
                    "[highlight.{name}] must be a table and was ignored"
                ));
                continue;
            };
            self.parse_highlight_fields(group, fields);
        }
    }

    fn parse_highlight_fields(&mut self, group: HighlightGroup, fields: &toml::Table) {
        for (field, value) in fields {
            match field.as_str() {
                "link" => match value.as_str() {
                    Some("none") => {
                        self.theme.highlight_mut(group).link = Some(HighlightLink::Detached);
                    }
                    Some(name) => match HighlightGroup::from_name(name) {
                        Some(link) => {
                            self.theme.highlight_mut(group).link =
                                Some(HighlightLink::Inherit(link));
                        }
                        None => self.warnings.push(format!(
                            "[highlight.{}] link references unknown group {name} and was ignored",
                            group.name()
                        )),
                    },
                    None => self.type_warning(group, field, "a string"),
                },
                "foreground" | "background" => match value.as_str() {
                    Some(raw) => {
                        let named = self.reader.named(raw);
                        // A terminal's colors have no opacity
                        let raw = named
                            .map_or_else(|| raw.to_owned(), |color| format!("#{:06x}", color >> 8));
                        let options = self.theme.highlight_mut(group);
                        let channel = if field == "foreground" {
                            &mut options.foreground
                        } else {
                            &mut options.background
                        };
                        *channel = Some(raw);
                    }
                    None => self.type_warning(group, field, "a string"),
                },
                "bold" | "italic" | "dim" | "underline" | "strikethrough" => {
                    let Some(enabled) = value.as_bool() else {
                        self.type_warning(group, field, "a boolean");
                        continue;
                    };
                    let options = self.theme.highlight_mut(group);
                    let flag = match field.as_str() {
                        "bold" => &mut options.bold,
                        "italic" => &mut options.italic,
                        "dim" => &mut options.dim,
                        "underline" => &mut options.underline,
                        _ => &mut options.strikethrough,
                    };
                    *flag = Some(enabled);
                }
                _ => self.warnings.push(format!(
                    "[highlight.{}] {field} is unknown and was ignored",
                    group.name()
                )),
            }
        }
    }

    fn type_warning(&mut self, group: HighlightGroup, field: &str, expected: &str) {
        self.warnings.push(format!(
            "[highlight.{}] {field} must be {expected} and was ignored",
            group.name()
        ));
    }
}
