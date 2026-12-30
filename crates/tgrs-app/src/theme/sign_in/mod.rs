//! `[sign_in]`: the screens to sign in with.

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// The narrowest and the widest form, in logical pixels.
const WIDTHS: (f32, f32) = (240.0, 800.0);

/// `[sign_in]`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SignIn {
    /// Where everything is, and what it says.
    pub layout: Layout,
    /// The form's width; `None` for the layout's own.
    pub width: Option<f32>,
    /// How the phone number is typed.
    pub phone: Phone,
    /// Where the countries to choose from are.
    pub countries: Countries,
    /// How a code is typed.
    pub code: Code,
    /// The start page has a colored cover.
    pub cover: bool,
    /// Who has to sign in can start before there is a connection.
    pub start_at_once: bool,
    /// The main button is as wide as the form, and the other things to do are links under it.
    pub wide_buttons: bool,
    /// What to do with a QR code is a list.
    pub numbered_steps: bool,
    /// The pages after the first have a button for what can be set without an account.
    pub settings: bool,
}

/// Where the parts of the screen are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// On a card in the middle of the window.
    #[default]
    Card,
    /// All over the window, as in Telegram Desktop.
    Page,
}

/// How the phone number is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phone {
    /// In one field.
    #[default]
    Joined,
    /// The calling code in a field of its own, beside the rest.
    Split,
}

const PHONES: [(&str, Phone); 2] = [("joined", Phone::Joined), ("split", Phone::Split)];

/// Where the countries to choose from are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Countries {
    /// In a list under what opens it.
    #[default]
    List,
    /// In a box over the window.
    Box,
}

const COUNTRIES: [(&str, Countries); 2] = [("list", Countries::List), ("box", Countries::Box)];

/// How a code is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Code {
    /// In a text box.
    #[default]
    Field,
    /// Every digit in a cell of its own; the last one sends them. A code that isn't made of
    /// digits, or nobody knows of how many, still has a text box.
    Cells,
}

const CODES: [(&str, Code); 2] = [("field", Code::Field), ("cells", Code::Cells)];

const LAYOUTS: [(&str, Layout); 2] = [("card", Layout::Card), ("page", Layout::Page)];

impl SignIn {
    /// The form's width.
    pub fn width(&self) -> f32 {
        self.width.unwrap_or(match self.layout {
            Layout::Card => 420.0,
            Layout::Page => 300.0,
        })
    }

    /// Lays `[sign_in]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[sign_in] {name}");
            let flag = match name.as_str() {
                "layout" => {
                    let layout = reader.choice(&entry, value, &LAYOUTS);
                    self.layout = layout.unwrap_or(self.layout);
                    continue;
                }
                "phone" => {
                    self.phone = reader.choice(&entry, value, &PHONES).unwrap_or(self.phone);
                    continue;
                }
                "countries" => {
                    let countries = reader.choice(&entry, value, &COUNTRIES);
                    self.countries = countries.unwrap_or(self.countries);
                    continue;
                }
                "code" => {
                    self.code = reader.choice(&entry, value, &CODES).unwrap_or(self.code);
                    continue;
                }
                "width" => {
                    let width = reader.number(&entry, value, WIDTHS.0, WIDTHS.1);
                    self.width = width.or(self.width);
                    continue;
                }
                "cover" => &mut self.cover,
                "start_at_once" => &mut self.start_at_once,
                // A path is the theme's to read
                "logo" => continue,
                "wide_buttons" => &mut self.wide_buttons,
                "numbered_steps" => &mut self.numbered_steps,
                "settings" => &mut self.settings,
                _ => {
                    reader.skip(&entry, "is unknown");
                    continue;
                }
            };
            *flag = reader.flag(&entry, value).unwrap_or(*flag);
        }
    }
}
