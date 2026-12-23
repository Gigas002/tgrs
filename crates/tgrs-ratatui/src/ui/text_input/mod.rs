//! A one-line text input for popups: typing, a cursor and the usual editing
//! keys, and the part of the text that keeps the cursor in view.

use crate::app::action::Modifiers;
use crossterm::event::KeyCode;
use unicode_width::UnicodeWidthStr;

/// A line of text being typed, with a cursor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextInput {
    text: String,
    /// The cursor, in characters into `text`.
    cursor: usize,
}

impl TextInput {
    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Empties it.
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }

    /// Replaces the text with `text`, on one line, the cursor at its end.
    pub fn set(&mut self, text: &str) {
        self.clear();
        self.insert(text);
    }

    /// The byte offset of the cursor.
    fn cursor_byte(&self) -> usize {
        self.text
            .char_indices()
            .nth(self.cursor)
            .map_or(self.text.len(), |(i, _)| i)
    }

    fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// Inserts `text` at the cursor on one line: line breaks become spaces, and other
    /// control characters are left out.
    pub fn insert(&mut self, text: &str) {
        let text: String = text
            .chars()
            .map(|c| if c == '\n' { ' ' } else { c })
            .filter(|c| !c.is_control())
            .collect();
        let at = self.cursor_byte();
        self.text.insert_str(at, &text);
        self.cursor += text.chars().count();
    }

    /// Handles an editing key; whether the text changed.
    pub fn handle_key(&mut self, key: KeyCode, modifiers: Modifiers) -> bool {
        let before = self.text.len();
        match key {
            // Clear up to the cursor, like a shell
            KeyCode::Char('u') if modifiers.control => {
                self.text.drain(..self.cursor_byte());
                self.cursor = 0;
            }
            KeyCode::Char(c) if !modifiers.control && !modifiers.alt => {
                self.insert(c.encode_utf8(&mut [0; 4]));
            }
            KeyCode::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                let at = self.cursor_byte();
                self.text.remove(at);
            }
            KeyCode::Delete if self.cursor < self.len() => {
                let at = self.cursor_byte();
                self.text.remove(at);
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.len()),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.len(),
            _ => {}
        }
        self.text.len() != before
    }

    /// The text shown in `width` columns, scrolled so the cursor is in view,
    /// and the cursor's column in it.
    pub fn visible(&self, width: usize) -> (String, usize) {
        let before: Vec<char> = self.text.chars().take(self.cursor).collect();
        let mut skip = 0;
        while before[skip..].iter().collect::<String>().width() > width.saturating_sub(1)
            && skip < before.len()
        {
            skip += 1;
        }
        let column = before[skip..].iter().collect::<String>().width();
        (self.text.chars().skip(skip).collect(), column)
    }
}

#[cfg(test)]
mod tests;
