//! Reads `theme.toml` leaf by leaf: a wrong entry is skipped with a warning that names it,
//! so a typo costs one setting and not the theme.

use std::collections::HashMap;

use tgrs_assets::Tokens;

#[cfg(test)]
mod tests;

/// `#RRGGBB` or `#RRGGBBAA` as `0xRRGGBBAA`.
pub fn hex(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(value << 8 | 0xff),
        8 => Some(value),
        _ => None,
    }
}

/// The colors of `[palette]` by name, and what was wrong in the file so far.
#[derive(Debug, Default)]
pub struct Reader {
    palette: HashMap<String, u32>,
    /// One line for each entry that was skipped.
    pub warnings: Vec<String>,
}

impl Reader {
    /// Says that `entry` was skipped, and why.
    pub fn skip(&mut self, entry: &str, why: &str) {
        self.warnings.push(format!("{entry} {why} and was ignored"));
    }

    /// The fields of the table `name`.
    pub fn table<'a>(&mut self, name: &str, value: &'a toml::Value) -> Option<&'a toml::Table> {
        let table = value.as_table();
        if table.is_none() {
            self.skip(&format!("[{name}]"), "must be a table");
        }
        table
    }

    /// Takes the colors of `[palette]`.
    pub fn read_palette(&mut self, fields: &toml::Table) {
        for (name, value) in fields {
            match value.as_str().and_then(hex) {
                Some(color) => {
                    self.palette.insert(name.clone(), color);
                }
                None => self.skip(
                    &format!("[palette] {name}"),
                    "must be \"#RRGGBB\" or \"#RRGGBBAA\"",
                ),
            }
        }
    }

    /// A color: hex digits, a name of the palette or, with `tokens`, one of theirs.
    pub fn color(
        &mut self,
        entry: &str,
        value: &toml::Value,
        tokens: Option<&Tokens>,
    ) -> Option<u32> {
        let color = value.as_str().and_then(|text| {
            hex(text)
                .or_else(|| self.palette.get(text).copied())
                .or_else(|| tokens?.find_color(text))
        });
        if color.is_none() {
            let why = if tokens.is_some() {
                "must be a hex color, or a name of [palette] or [colors]"
            } else {
                "must be a hex color or a name of [palette]"
            };
            self.skip(entry, why);
        }
        color
    }

    /// A number from `min` to `max`.
    pub fn number(&mut self, entry: &str, value: &toml::Value, min: f32, max: f32) -> Option<f32> {
        let number = value
            .as_float()
            .or_else(|| value.as_integer().map(|n| n as f64))
            .map(|n| n as f32)
            .filter(|n| (min..=max).contains(n));
        if number.is_none() {
            self.skip(entry, &format!("must be a number from {min} to {max}"));
        }
        number
    }
}
