//! `[forms]`: the text boxes of every form, such as signing in and editing the profile.

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// The smallest and the largest text of a field, in logical pixels.
const SIZES: (f32, f32) = (6.0, 64.0);

/// `[forms]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Forms {
    /// What a field is.
    pub fields: Fields,
    /// The size of what is typed; `None` for that of other text boxes.
    pub text_size: Option<f32>,
    /// A password has a button that shows it.
    pub reveal: bool,
}

/// What a field of a form is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fields {
    /// A box of another color.
    Filled,
    /// A line under the text, with what the field is for above it once something is there.
    Underlined,
}

const FIELDS: [(&str, Fields); 2] = [
    ("filled", Fields::Filled),
    ("underlined", Fields::Underlined),
];

impl Default for Forms {
    fn default() -> Self {
        Self {
            fields: Fields::Filled,
            text_size: None,
            reveal: true,
        }
    }
}

impl Forms {
    /// Lays `[forms]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[forms] {name}");
            match name.as_str() {
                "fields" => {
                    self.fields = reader.choice(&entry, value, &FIELDS).unwrap_or(self.fields);
                }
                "text_size" => {
                    let size = reader.number(&entry, value, SIZES.0, SIZES.1);
                    self.text_size = size.or(self.text_size);
                }
                "reveal" => self.reveal = reader.flag(&entry, value).unwrap_or(self.reveal),
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
