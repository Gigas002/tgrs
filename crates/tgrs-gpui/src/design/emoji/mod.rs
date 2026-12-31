//! The font of emoji as one that GPUI falls back to.
//!
//! GPUI leaves out the fonts asked for that have no "m", since its editor measures with it, and
//! a font of emoji has none. Those emoji that another font has, such as a heart, are then drawn
//! with that, in one color.

use std::{borrow::Cow, cell::RefCell, collections::BTreeSet};

use gpui::App;
use tgrs_assets::fonts::Fonts;

#[cfg(test)]
mod tests;

/// What GPUI looks for.
const LETTER: u32 = 'm' as u32;

thread_local! {
    /// The families that GPUI has got. It draws on one thread.
    static GIVEN: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
}

/// Gives GPUI the font of emoji in `fonts` so that it uses it.
pub(super) fn install_emoji(fonts: &mut Fonts, cx: &App) {
    let Some(name) = fonts.emoji() else {
        return;
    };
    if GIVEN.with_borrow(|given| given.contains(&name)) {
        return;
    }
    let file = fonts.font(&name, false);
    if let Some(copy) = file.and_then(|file| with_letter((*file.data).as_ref())) {
        // Without it these emoji have one color
        let _ = cx.text_system().add_fonts(vec![Cow::Owned(copy)]);
    }
    GIVEN.with_borrow_mut(|given| given.insert(name));
}

fn number(file: &[u8], at: usize) -> Option<usize> {
    let bytes = file.get(at..)?.first_chunk()?;
    usize::try_from(u32::from_be_bytes(*bytes)).ok()
}

fn short(file: &[u8], at: usize) -> Option<usize> {
    let bytes = file.get(at..)?.first_chunk()?;
    Some(usize::from(u16::from_be_bytes(*bytes)))
}

/// A copy of the font `file` that has a sign for [`LETTER`], if it had none: that of the first
/// character after it, which is `©` in a font of emoji and is in every other font too. Nothing in
/// the file moves.
fn with_letter(file: &[u8]) -> Option<Vec<u8>> {
    let mut tables = (0..short(file, 4)?).map(|table| 12 + table * 16);
    let map = tables.find(|at| file.get(*at..*at + 4) == Some(b"cmap"))?;
    let map = number(file, map + 8)?;
    let mut copy = None;
    for part in 0..short(file, map + 2)? {
        let part = map + number(file, map + 4 + part * 8 + 4)?;
        // Groups of characters in a row, in order: the first, the last, and the sign of the first
        if short(file, part)? != 12 {
            continue;
        }
        let groups = part + 16;
        let count = number(file, part + 12)?;
        let after = (0..count).map(|group| groups + group * 12);
        let mut after =
            after.skip_while(|at| number(file, at + 4).is_some_and(|last| last < LETTER as usize));
        let next = after.next()?;
        let (first, last) = (number(file, next)?, number(file, next + 4)?);
        if first <= LETTER as usize || first != last {
            return None;
        }
        let copy = copy.get_or_insert_with(|| file.to_vec());
        copy[next..next + 4].copy_from_slice(&LETTER.to_be_bytes());
        copy[next + 4..next + 8].copy_from_slice(&LETTER.to_be_bytes());
    }
    copy
}
