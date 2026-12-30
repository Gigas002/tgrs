//! `[fonts]`: the font of each element.

use tgrs_assets::Tokens;

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// The smallest and the largest text of an element, in logical pixels.
const SIZES: (f32, f32) = (6.0, 96.0);
/// The same for the size all others follow, as [`Tokens::new`] takes it.
const BASE_SIZES: (f32, f32) = (10.0, 28.0);

macro_rules! elements {
    ($($(#[$doc:meta])* $element:ident = $name:literal, $token:literal, $bold:literal;)*) => {
        /// What has a font of its own.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Element {
            $($(#[$doc])* $element,)*
        }

        impl Element {
            /// Every element.
            pub const ALL: &[Self] = &[$(Self::$element,)*];

            /// Its name in `theme.toml`.
            pub const fn name(self) -> &'static str {
                match self { $(Self::$element => $name,)* }
            }

            /// The size token it has unless the theme says otherwise.
            const fn token(self) -> &'static str {
                match self { $(Self::$element => $token,)* }
            }

            const fn bold(self) -> bool {
                match self { $(Self::$element => $bold,)* }
            }
        }
    };
}

elements! {
    /// The text of a message.
    Message = "message", "text.body", false;
    /// Who a message is from.
    Sender = "sender", "text.small", true;
    /// Times, in the chat list and in messages.
    Time = "time", "text.micro", false;
    /// A chat's name in the chat list.
    ChatName = "chat_name", "text.body", true;
    /// A chat's last message in the chat list.
    ChatPreview = "chat_preview", "text.small", false;
    /// The title of a panel, such as the open chat's name.
    PanelTitle = "panel_title", "text.body", true;
    /// The line under a panel's title.
    PanelSubtitle = "panel_subtitle", "text.small", false;
    /// A folder's name.
    Folder = "folder", "text.micro", false;
    /// Text on buttons and in menus.
    Button = "button", "text.body", false;
    /// What is typed.
    Input = "input", "text.body", false;
    /// Unread counts.
    Badge = "badge", "text.micro", true;
    /// Code in messages.
    Code = "code", "text.body", false;
}

/// The font of an element.
#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    /// Its family; `None` for the theme's (for [`Element::Code`], the monospace one).
    pub family: Option<String>,
    /// In logical pixels.
    pub size: f32,
    /// Bold text.
    pub bold: bool,
}

/// The fonts of a theme.
#[derive(Debug, Clone, PartialEq)]
pub struct Fonts {
    /// The family of what has none of its own.
    pub family: String,
    /// The fonts for what a family has no character for; no others are used, unless `system`
    /// is among them.
    pub fallback: Vec<String>,
    /// The size of a message, which the `text` tokens follow.
    pub size: f32,
    elements: Vec<Font>,
}

impl Fonts {
    /// The built-in fonts at the sizes of `tokens`.
    pub fn new(tokens: &Tokens) -> Self {
        let font = |element: &Element| Font {
            family: None,
            size: tokens.size(element.token()),
            bold: element.bold(),
        };
        Self {
            family: "sans-serif".to_owned(),
            fallback: ["sans-serif", "monospace", "emoji", "system"]
                .map(str::to_owned)
                .to_vec(),
            size: tokens.size("text.body"),
            elements: Element::ALL.iter().map(font).collect(),
        }
    }

    /// The font of `element`.
    pub fn get(&self, element: Element) -> &Font {
        &self.elements[element as usize]
    }

    /// The families the elements have of their own, each once.
    pub fn families(&self) -> Vec<&str> {
        let mut families = Vec::new();
        for family in self.elements.iter().filter_map(|f| f.family.as_deref()) {
            if !families.contains(&family) {
                families.push(family);
            }
        }
        families
    }

    /// Whether `other` needs the same font files: finding them takes a while.
    pub fn same_files(&self, other: &Self) -> bool {
        self.family == other.family
            && self.fallback == other.fallback
            && self.families() == other.families()
    }

    /// `size` of `[fonts]`, which the sizes of the tokens depend on.
    pub(super) fn read_size(reader: &mut Reader, fields: &toml::Table) -> Option<f32> {
        let value = fields.get("size")?;
        reader.number("[fonts] size", value, BASE_SIZES.0, BASE_SIZES.1)
    }

    /// Lays `[fonts]` over these, but for its `size`.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[fonts] {name}");
            let element = Element::ALL.iter().find(|e| e.name() == name);
            match (name.as_str(), element) {
                ("size", _) => {}
                ("family", _) => {
                    if let Some(family) = reader.text(&entry, value) {
                        self.family = family;
                    }
                }
                ("fallback", _) => {
                    if let Some(families) = reader.texts(&entry, value) {
                        self.fallback = families;
                    }
                }
                (_, Some(element)) => {
                    if let Some(fields) = reader.table(&format!("fonts.{name}"), value) {
                        self.elements[*element as usize].read(reader, name, fields);
                    }
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}

impl Font {
    fn read(&mut self, reader: &mut Reader, element: &str, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[fonts.{element}] {name}");
            match name.as_str() {
                "family" => self.family = reader.text(&entry, value).or(self.family.take()),
                "size" => {
                    let size = reader.number(&entry, value, SIZES.0, SIZES.1);
                    self.size = size.unwrap_or(self.size);
                }
                "bold" => self.bold = reader.flag(&entry, value).unwrap_or(self.bold),
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
