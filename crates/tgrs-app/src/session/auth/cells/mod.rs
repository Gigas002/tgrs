//! What the keys do in a code with a cell for each of its digits, one of which is active.

#[cfg(test)]
mod tests;

/// A key that means something in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKey<'a> {
    /// It types this.
    Text(&'a str),
    /// To the next cell.
    Next,
    /// To the one before.
    Before,
    /// To the first one.
    First,
    /// To the last one.
    Last,
    /// Takes out the digit of the active cell.
    Delete,
    /// Takes out that one too, or the one before if there is none.
    Backspace,
}

/// What came of a [`CellKey`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    /// This is the code now, and that cell the active one.
    Code(String, usize),
    /// Another cell is active.
    Goes(usize),
    /// It has no place there.
    Refused,
}

impl CellKey<'_> {
    /// It is pressed in cell `at` of `count`, of which the first ones have the digits of `code`.
    pub fn typed(self, code: &str, at: usize, count: usize) -> Typed {
        // After the last digit nothing can be typed
        let last = code.len().min(count.saturating_sub(1));
        let at = at.min(last);
        let before = &code[..at];
        let after = code.get(at + 1..).unwrap_or_default();
        let without = || Typed::Code(format!("{before}{after}"), at);
        match self {
            Self::Next | Self::Text(" ") => Typed::Goes(if at < last { at + 1 } else { 0 }),
            Self::Text(text) if text.chars().all(|c| c.is_ascii_digit()) => {
                let next = (at + 1).min(count.saturating_sub(1));
                Typed::Code(format!("{before}{text}{after}"), next)
            }
            Self::Text(_) => Typed::Refused,
            Self::Before => Typed::Goes(at.checked_sub(1).unwrap_or(last)),
            Self::First => Typed::Goes(0),
            Self::Last => Typed::Goes(last),
            Self::Delete => without(),
            Self::Backspace if at < code.len() => without(),
            Self::Backspace => {
                let at = at.saturating_sub(1);
                Typed::Code(code[..at].to_owned(), at)
            }
        }
    }
}
