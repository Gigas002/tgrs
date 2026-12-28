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

    /// The color called `name` in `[palette]`.
    pub fn named(&self, name: &str) -> Option<u32> {
        self.palette.get(name).copied()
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
                .or_else(|| self.named(text))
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

    /// `true` or `false`.
    pub fn flag(&mut self, entry: &str, value: &toml::Value) -> Option<bool> {
        let flag = value.as_bool();
        if flag.is_none() {
            self.skip(entry, "must be true or false");
        }
        flag
    }

    /// Text that isn't empty.
    pub fn text(&mut self, entry: &str, value: &toml::Value) -> Option<String> {
        let text = value.as_str().map(str::trim).filter(|s| !s.is_empty());
        if text.is_none() {
            self.skip(entry, "must be text");
        }
        text.map(str::to_owned)
    }

    /// A list of texts.
    pub fn texts(&mut self, entry: &str, value: &toml::Value) -> Option<Vec<String>> {
        let texts = value.as_array().and_then(|items| {
            let texts = items.iter().map(|item| item.as_str().map(str::to_owned));
            texts.collect::<Option<Vec<_>>>()
        });
        if texts.is_none() {
            self.skip(entry, "must be a list of texts");
        }
        texts
    }

    /// One of `choices`, by its name.
    pub fn choice<T: Copy>(
        &mut self,
        entry: &str,
        value: &toml::Value,
        choices: &[(&str, T)],
    ) -> Option<T> {
        let chosen = value
            .as_str()
            .and_then(|text| choices.iter().find(|(name, _)| *name == text));
        if chosen.is_none() {
            let names: Vec<_> = choices.iter().map(|(name, _)| *name).collect();
            self.skip(entry, &format!("must be one of {}", names.join(", ")));
        }
        chosen.map(|(_, choice)| *choice)
    }
}
