//! The design tokens: colors and sizes by name, like `surface.window` or `space.md`.

use std::{collections::HashMap, sync::LazyLock};

use serde_json::Value;

/// The font size the `text` tokens are written for.
const BODY_SIZE: f32 = 14.0;

/// Telegram Desktop's Night theme.
static NIGHT: LazyLock<Values> = LazyLock::new(|| {
    Values::parse(include_str!("../../assets/tokens/telegram-night.json"))
        .expect("assets/tokens/telegram-night.json is embedded and tested")
});

#[derive(Debug, Default)]
struct Values {
    colors: HashMap<String, Color>,
    sizes: HashMap<String, Length>,
}

#[derive(Debug)]
enum Length {
    /// Logical pixels.
    Is(f32),
    /// The size of the token called so, also when the theme gives that another.
    Like(String),
}

#[derive(Debug)]
enum Color {
    /// `0xRRGGBBAA`.
    Is(u32),
    /// The color of the token called so, also when the theme gives that another; with an
    /// opacity of its own, if there is one.
    Like(String, Option<u8>),
}

impl Values {
    /// Reads W3C design tokens: a token is an object with a `$value`, and is called by the
    /// path to it inside `color` or `dimension`. `{color.accent.primary}` is the value of
    /// another color, and `{color.accent.primary}80` half of it; `{dimension.space.sm}` that
    /// of another size.
    fn parse(json: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut values = Self::default();
        for (group, tokens) in root.as_object().ok_or("not an object")? {
            if !group.starts_with('$') {
                values.read("", tokens)?;
            }
        }
        Ok(values)
    }

    fn read(&mut self, path: &str, token: &Value) -> Result<(), String> {
        let fields = token.as_object().ok_or(format!("{path}: not an object"))?;
        let Some(value) = fields.get("$value") else {
            for (name, token) in fields.iter().filter(|(name, _)| !name.starts_with('$')) {
                let path = match path {
                    "" => name.clone(),
                    path => format!("{path}.{name}"),
                };
                self.read(&path, token)?;
            }
            return Ok(());
        };
        let value = value.as_str().ok_or(format!("{path}: not a string"))?;
        let unknown = || format!("{path}: {value:?}");
        let other = value.strip_prefix("{color.");
        if let Some((name, opacity)) = other.and_then(|rest| rest.split_once('}')) {
            let opacity = match opacity {
                "" => None,
                hex => Some(u8::from_str_radix(hex, 16).map_err(|_| unknown())?),
            };
            let like = Color::Like(name.to_owned(), opacity);
            self.colors.insert(path.to_owned(), like);
        } else if let Some(hex) = value.strip_prefix('#') {
            let rgb = u32::from_str_radix(hex, 16).map_err(|_| unknown())?;
            let color = match hex.len() {
                6 => rgb << 8 | 0xff,
                8 => rgb,
                _ => return Err(unknown()),
            };
            self.colors.insert(path.to_owned(), Color::Is(color));
        } else {
            let other = value.strip_prefix("{dimension.");
            let size = match other.and_then(|rest| rest.strip_suffix('}')) {
                Some(other) => Some(Length::Like(other.to_owned())),
                None => value
                    .strip_suffix("px")
                    .and_then(|px| px.parse().ok())
                    .map(Length::Is),
            };
            self.sizes
                .insert(path.to_owned(), size.ok_or_else(unknown)?);
        }
        Ok(())
    }
}

/// The tokens in the user's font size and density, with the user's own values.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    text_scale: f32,
    compact: bool,
    own_colors: HashMap<String, u32>,
    own_sizes: HashMap<String, f32>,
}

impl Tokens {
    /// The Night theme with text of `font_size` logical pixels, and less space around things
    /// if `compact`.
    pub fn new(font_size: f32, compact: bool) -> Self {
        Self {
            text_scale: font_size.clamp(10.0, 28.0) / BODY_SIZE,
            compact,
            own_colors: HashMap::new(),
            own_sizes: HashMap::new(),
        }
    }

    /// Makes `color` (`0xRRGGBBAA`) the color called `name`.
    pub fn set_color(&mut self, name: &str, color: u32) {
        self.own_colors.insert(name.to_owned(), color);
    }

    /// Makes `size` the size called `name`, whatever the font size and the density are.
    pub fn set_size(&mut self, name: &str, size: f32) {
        self.own_sizes.insert(name.to_owned(), size);
    }

    /// The color called `name`, if there is one.
    pub fn find_color(&self, name: &str) -> Option<u32> {
        if let Some(color) = self.own_colors.get(name) {
            return Some(*color);
        }
        match NIGHT.colors.get(name)? {
            Color::Is(color) => Some(*color),
            Color::Like(other, None) => self.find_color(other),
            Color::Like(other, Some(opacity)) => {
                Some(self.find_color(other)? & 0xffff_ff00 | u32::from(*opacity))
            }
        }
    }

    /// The size called `name`, if there is one.
    pub fn find_size(&self, name: &str) -> Option<f32> {
        if let Some(size) = self.own_sizes.get(name) {
            return Some(*size);
        }
        let compact = self.compact.then(|| name.strip_prefix("space.")).flatten();
        let size = match compact {
            Some(step) => NIGHT.sizes.get(&format!("spaceCompact.{step}")),
            None => NIGHT.sizes.get(name),
        }?;
        match size {
            Length::Is(size) if name.starts_with("text.") => Some(size * self.text_scale),
            Length::Is(size) => Some(*size),
            Length::Like(other) => self.find_size(other),
        }
    }

    /// The color called `name`, as `0xRRGGBBAA`.
    ///
    /// # Panics
    /// If there is none: a frontend's tests ask for every color it uses.
    pub fn color(&self, name: &str) -> u32 {
        self.find_color(name)
            .unwrap_or_else(|| panic!("no color token {name}"))
    }

    /// The size called `name`, in logical pixels: `text` follows the font size, `space`
    /// the density.
    ///
    /// # Panics
    /// If there is none, as [`Self::color`].
    pub fn size(&self, name: &str) -> f32 {
        self.find_size(name)
            .unwrap_or_else(|| panic!("no size token {name}"))
    }

    /// The color of a person's name and picture, by their ID.
    pub fn peer(&self, id: i64) -> u32 {
        self.color(&format!("peer.{}", id.unsigned_abs() % 8 + 1))
    }
}

#[cfg(test)]
mod tests;
