//! `[controls]`: the look of each kind of control. What a theme leaves out is `None`, and
//! the design system's own.

use tgrs_assets::Tokens;

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// The largest corner, padding or border, in logical pixels.
const MAX: f32 = 200.0;

macro_rules! controls {
    ($($(#[$doc:meta])* $control:ident = $name:literal,)*) => {
        /// A kind of control.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Control {
            $($(#[$doc])* $control,)*
        }

        impl Control {
            /// Every kind.
            pub const ALL: &[Self] = &[$(Self::$control,)*];

            /// Its name in `theme.toml`.
            pub const fn name(self) -> &'static str {
                match self { $(Self::$control => $name,)* }
            }
        }
    };
}

controls! {
    /// A button with a text.
    Button = "button",
    /// A button with an icon.
    IconButton = "icon_button",
    /// A small button of a group.
    Chip = "chip",
    /// A tab of a bar.
    Tab = "tab",
    /// A text box.
    Input = "input",
    /// A message of someone else.
    BubbleIn = "bubble_in",
    /// A message of the user's own.
    BubbleOut = "bubble_out",
    /// An unread count.
    Badge = "badge",
    /// A chat in the chat list.
    ChatRow = "chat_row",
    /// Menus and popovers.
    Menu = "menu",
}

/// How a control looks; `None` for the design system's own. Colors are `0xRRGGBBAA`,
/// lengths logical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Style {
    /// How round its corners are.
    pub radius: Option<f32>,
    /// Around what is in it: at its sides, and over and under it.
    pub padding: Option<[f32; 2]>,
    /// Behind it.
    pub background: Option<u32>,
    /// Its text or icon.
    pub foreground: Option<u32>,
    /// Behind it, under the pointer; messages and counts have none.
    pub hover: Option<u32>,
    /// Its border.
    pub border: Option<u32>,
    /// How thick the border is.
    pub border_width: Option<f32>,
}

/// The look of every kind of control.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Controls {
    styles: [Style; Control::ALL.len()],
}

impl Controls {
    /// The look of `control`.
    pub const fn get(&self, control: Control) -> Style {
        self.styles[control as usize]
    }

    /// Lays `[controls]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table, tokens: &Tokens) {
        for (name, value) in fields {
            let Some(control) = Control::ALL.iter().find(|c| c.name() == name) else {
                reader.skip(&format!("[controls.{name}]"), "is unknown");
                continue;
            };
            if let Some(fields) = reader.table(&format!("controls.{name}"), value) {
                self.styles[*control as usize].read(reader, *control, fields, tokens);
            }
        }
    }
}

impl Style {
    fn read(
        &mut self,
        reader: &mut Reader,
        control: Control,
        fields: &toml::Table,
        tokens: &Tokens,
    ) {
        use Control::{Badge, BubbleIn, BubbleOut};
        let hovers = !matches!(control, Badge | BubbleIn | BubbleOut);
        for (name, value) in fields {
            let entry = format!("[controls.{}] {name}", control.name());
            if name == "hover" && !hovers {
                reader.skip(&entry, "does nothing: this isn't a button");
                continue;
            }
            let color = match name.as_str() {
                "background" => &mut self.background,
                "foreground" => &mut self.foreground,
                "hover" => &mut self.hover,
                "border" => &mut self.border,
                "radius" => {
                    self.radius = reader.number(&entry, value, 0.0, MAX).or(self.radius);
                    continue;
                }
                "border_width" => {
                    let width = reader.number(&entry, value, 0.0, MAX);
                    self.border_width = width.or(self.border_width);
                    continue;
                }
                "padding" => {
                    self.padding = padding(reader, &entry, value).or(self.padding);
                    continue;
                }
                _ => {
                    reader.skip(&entry, "is unknown");
                    continue;
                }
            };
            *color = reader.color(&entry, value, Some(tokens)).or(*color);
        }
    }
}

/// `8`, or `[12, 6]` for the sides and for over and under.
fn padding(reader: &mut Reader, entry: &str, value: &toml::Value) -> Option<[f32; 2]> {
    match value.as_array().map(Vec::as_slice) {
        None => reader.number(entry, value, 0.0, MAX).map(|all| [all, all]),
        Some([x, y]) => {
            let x = reader.number(entry, x, 0.0, MAX)?;
            Some([x, reader.number(entry, y, 0.0, MAX)?])
        }
        Some(_) => {
            reader.skip(entry, "must be a number or two of them");
            None
        }
    }
}
