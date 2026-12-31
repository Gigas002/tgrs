//! Files, songs and voice messages as circles with their names (`[chat] files = "circle"`).

use tgrs_app::session::{
    Action, MessageOp,
    view_model::message::{
        MediaVm, MessageVm,
        file::{FileVm, bars},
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
    tokens::Theme,
};

use super::super::super::act;
use super::{Part, small_picture};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// How round the corners of a document's picture are, and those that are at a round corner of the
/// bubble.
const PICTURE_CORNERS: [f64; 2] = [4.0, 12.0];

/// The file, the song or the voice message in `m`, with `others` over and under it, and what it
/// ends with.
pub(super) fn row(
    s: &mut AppState,
    m: &MessageVm,
    look: &Bubble,
    (media, shown): (&MediaVm, &FileVm),
    others: [bool; 2],
    end: Option<End<AppState>>,
    theme: Theme,
) -> Part {
    let most = most_bars(look.content_width(&theme), &theme.spacing);
    let name = match &shown.name {
        Some(name) => Name::Called(name.clone()),
        None => Name::Bars(bars(&shown.waveform, most)),
    };
    let corners = look.corners(&theme);
    let round = |corner: usize, others: bool| {
        let is_round = !others && corners[corner] > theme.spacing.bubble_tail;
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
        corners: [round(0, others[0]), square, square, round(3, others[1])],
        here: shown.icon != Icon::DownloadArrow,
        outgoing: m.outgoing,
        others,
        end,
    };
    let open = Action::Message(MessageOp::OpenMedia, m.id);
    file(shown, theme, |row| {
        pressable(row, Fill::NONE, Some(act(open)))
    })
}
