//! Files, songs and voice messages as circles with their names (`[chat] files = "circle"`).

use tgrs_app::session::{
    Action, MessageOp,
    view_model::message::{
        MessageVm,
        file::{Beside, FileRow, bars, rows},
    },
};
use tgrs_assets::Icon;
use tgrs_xilem_ui::{
    atoms::{
        message_text::End,
        pressable::{Fill, pressable},
    },
    molecules::{
        bubble::Bubble,
        file::{File, Name, file, most_bars},
    },
    tokens::{Spacing, Theme},
};
use xilem::masonry::kurbo::Insets;

use super::super::super::act;
use super::{Part, small_picture, words};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// How round the corners of a document's picture are, and those that are at a round corner of the
/// bubble.
const PICTURE_CORNERS: [f64; 2] = [4.0, 12.0];

/// The space between a file and what is `beside` it, which is `other` if that is no part of its
/// album.
fn margin(beside: Beside, other: f64, sizes: &Spacing) -> Option<f64> {
    match beside {
        Beside::Nothing => None,
        Beside::Other => Some(other),
        Beside::Words => Some(sizes.file_album_margin),
        // The next one has as much
        Beside::File => Some(sizes.file_album_margin + sizes.part_gap / 2.0),
    }
}

/// The files of `m` with `others` over and under them, each with its text if there are more than
/// one. What is last in the bubble ends with `end`.
pub(super) fn files(
    s: &mut AppState,
    m: &MessageVm,
    look: &Bubble,
    others: [bool; 2],
    end: &mut Option<End<AppState>>,
    theme: Theme,
) -> Vec<Part> {
    let mut parts = Vec::new();
    let rows = rows(m, others);
    for (at, row) in rows.iter().enumerate() {
        let is_last = !others[1] && at + 1 == rows.len();
        let [_, under] = row.beside;
        let ends = if under == Beside::Nothing {
            end.take()
        } else {
            None
        };
        parts.push(one(s, row, look, ends, theme));
        if under == Beside::Words {
            // The time stays where it is, and the last text is a little higher
            let more = (look.padding(&theme)[1] - theme.spacing.file_album_margin).max(0.0);
            if let Some(end) = end.as_mut().filter(|_| is_last) {
                end.out.y += more;
            }
            parts.extend(words(s, row.message, is_last, end, theme));
            if is_last {
                let around = Insets::new(0.0, 0.0, 0.0, more);
                let text = parts.pop().map(|text| text.around(around));
                parts.extend(text);
            }
        }
    }
    parts
}

/// The file, the song or the voice message in `row`, and what it ends with.
fn one(
    s: &mut AppState,
    row: &FileRow<'_>,
    look: &Bubble,
    end: Option<End<AppState>>,
    theme: Theme,
) -> Part {
    let (m, media, shown) = (row.message, row.media, row.file);
    let sizes = &theme.spacing;
    let most = most_bars(look.content_width(&theme), sizes);
    let name = match &shown.name {
        Some(name) => Name::Called(name.clone()),
        None => Name::Bars(bars(&shown.waveform, most)),
    };
    let corners = look.corners(&theme);
    let [over, under] = row.beside;
    let round = |corner: usize, beside: Beside| {
        let is_round = beside == Beside::Nothing && corners[corner] > sizes.bubble_tail;
        PICTURE_CORNERS[usize::from(is_round)]
    };
    let [square, _] = PICTURE_CORNERS;
    let shown = File {
        icon: shown.icon.path(),
        badge: shown.to_download.then(|| Icon::DownloadArrow.path()),
        picture: small_picture(s, m.id, media),
        name,
        note: shown.note.clone(),
        press: shown.press,
        corners: [round(0, over), square, square, round(3, under)],
        here: shown.icon != Icon::DownloadArrow,
        outgoing: m.outgoing,
        margins: [
            margin(over, sizes.file_top, sizes),
            margin(under, sizes.file_bottom, sizes),
        ],
        end,
    };
    let open = Action::Message(MessageOp::OpenMedia, m.id);
    file(shown, theme, |row| {
        pressable(row, Fill::NONE, Some(act(open)))
    })
}
