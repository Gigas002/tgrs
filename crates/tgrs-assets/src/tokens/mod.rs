//! The design tokens: colors and sizes by name, like `surface.window` or `space.md`.

use std::{collections::HashMap, sync::LazyLock};

use serde_json::Value;

/// The font size the `text` tokens are written for.
const BODY_SIZE: f32 = 14.0;

/// Telegram Desktop's Night theme.
static NIGHT: LazyLock<Values> = LazyLock::new(|| {
    Values::parse(include_str!(concat!(
        env!("TGRS_ASSETS"),
        "/tokens/telegram-night.json"
    )))
    .expect("assets/tokens/telegram-night.json is embedded and tested")
});

#[derive(Debug, Default)]
struct Values {
    /// `0xRRGGBBAA`.
    colors: HashMap<String, u32>,
    /// Logical pixels.
    sizes: HashMap<String, f32>,
}

impl Values {
    /// Reads W3C design tokens: a token is an object with a `$value`, and is called by the
    /// path to it inside `color` or `dimension`.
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
        if let Some(hex) = value.strip_prefix('#') {
            let rgb = u32::from_str_radix(hex, 16).map_err(|_| unknown())?;
            let color = match hex.len() {
                6 => rgb << 8 | 0xff,
                8 => rgb,
                _ => return Err(unknown()),
            };
            self.colors.insert(path.to_owned(), color);
        } else {
            let size = value.strip_suffix("px").and_then(|px| px.parse().ok());
            self.sizes
                .insert(path.to_owned(), size.ok_or_else(unknown)?);
        }
        Ok(())
    }
}

/// The tokens in the user's font size and density.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tokens {
    text_scale: f32,
    compact: bool,
}

impl Tokens {
    /// The Night theme with text of `font_size` logical pixels, and less space around things
    /// if `compact`.
    pub fn new(font_size: f32, compact: bool) -> Self {
        Self {
            text_scale: font_size.clamp(10.0, 28.0) / BODY_SIZE,
            compact,
        }
    }

    /// The color called `name`, as `0xRRGGBBAA`.
    ///
    /// # Panics
    /// If there is none: a frontend's tests ask for every color it uses.
    pub fn color(&self, name: &str) -> u32 {
        match NIGHT.colors.get(name) {
            Some(color) => *color,
            None => panic!("no color token {name}"),
        }
    }

    /// The size called `name`, in logical pixels: `text` follows the font size, `space`
    /// the density.
    ///
    /// # Panics
    /// If there is none, as [`Self::color`].
    pub fn size(&self, name: &str) -> f32 {
        let compact = self.compact.then(|| name.strip_prefix("space.")).flatten();
        let size = match compact {
            Some(step) => NIGHT.sizes.get(&format!("spaceCompact.{step}")),
            None => NIGHT.sizes.get(name),
        };
        match size {
            Some(size) if name.starts_with("text.") => size * self.text_scale,
            Some(size) => *size,
            None => panic!("no size token {name}"),
        }
    }

    /// The color of a person's name and picture, by their ID.
    pub fn peer(&self, id: i64) -> u32 {
        self.color(&format!("peer.{}", id.unsigned_abs() % 8 + 1))
    }
}

#[cfg(test)]
mod tests;
