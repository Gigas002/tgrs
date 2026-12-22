//! Selecting part of a message's text with the mouse. A frontend finds the character under
//! the pointer and draws the selected range; what presses and drags select is decided here.

use std::ops::Range;

/// A stretch of one message's text, selected with the mouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSelection {
    /// The message.
    pub message_id: i64,
    /// Its whole text.
    text: String,
    /// Where the drag started (byte offset).
    anchor: usize,
    /// Where it is now (byte offset).
    cursor: usize,
    /// The mouse button is still down.
    pub dragging: bool,
}

impl TextSelection {
    /// The selection a press at byte `at` of the message's `text` starts: a drag, or with a
    /// double click the word there, and with a triple click everything.
    pub(super) fn press(message_id: i64, text: String, at: usize, clicks: usize) -> Self {
        let at = text.floor_char_boundary(at);
        let (range, dragging) = match clicks {
            0 | 1 => (at..at, true),
            2 => (word_at(&text, at), false),
            _ => (0..text.len(), false),
        };
        Self {
            message_id,
            text,
            anchor: range.start,
            cursor: range.end,
            dragging,
        }
    }

    /// The pointer is at byte `at` now.
    pub(super) fn drag(&mut self, at: usize) {
        if self.dragging {
            self.cursor = self.text.floor_char_boundary(at);
        }
    }

    /// The selected bytes, in order.
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    /// The selected text, if there is any.
    pub fn selected(&self) -> Option<&str> {
        self.text.get(self.range()).filter(|text| !text.is_empty())
    }

    /// Whether `text` is still the message's.
    pub(super) fn is_of(&self, text: &str) -> bool {
        self.text == text
    }
}

/// The bytes of the word around byte `at` of `text`, or of the space there.
fn word_at(text: &str, at: usize) -> Range<usize> {
    let (before, after) = text.split_at(at);
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, c)| !c.is_whitespace())
        .last()
        .map_or(at, |(i, _)| i);
    let end = after
        .find(char::is_whitespace)
        .map_or(text.len(), |i| at + i);
    if start < end {
        return start..end;
    }
    at..at + after.chars().next().map_or(0, char::len_utf8)
}

#[cfg(test)]
mod tests;
