//! Files, songs and voice messages as circles with their names (`[chat] files = "circle"`).

#[cfg(test)]
mod tests;

use rune::{El, Image};
use tgrs_app::session::{
    Action,
    view_model::message::{
        MessageVm,
        file::{Beside, FileRow, bars, elided, rows},
    },
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::{button::pressable, message_text::End},
    molecules::{
        bubble::Bubble,
        file::{self, File, Name},
    },
    tokens::Size,
};

use crate::app::{TelegramApp, run};

/// How round the corners of a document's picture are, and those that are at a round corner of the
/// bubble.
const PICTURE_CORNERS: [f32; 2] = [4.0, 12.0];

/// The space between a file and what is `beside` it, which is `other` if that is no part of its
/// album.
fn margin(beside: Beside, other: f32) -> Option<f32> {
    match beside {
        Beside::Nothing => None,
        Beside::Other => Some(other),
        Beside::Words => Some(Size::file_album_margin()),
        // The next one has as much
        Beside::File => Some(Size::file_album_margin() + Size::part_gap() / 2.0),
    }
}

impl TelegramApp {
    /// The files of `m` with `others` over and under them, each with its text if there are more
    /// than one. What is last in the bubble ends with `end`.
    pub(super) fn files(
        &self,
        m: &MessageVm,
        look: &Bubble,
        others: [bool; 2],
        end: &mut Option<End>,
        parts: &mut Vec<El>,
    ) {
        let rows = rows(m, others);
        for (at, row) in rows.iter().enumerate() {
            let is_last = !others[1] && at + 1 == rows.len();
            let [_, under] = row.beside;
            let ends = if under == Beside::Nothing {
                end.take()
            } else {
                None
            };
            parts.push(self.file(row, look, ends));
            if under == Beside::Words {
                // The time stays where it is, and the last text is a little higher
                let more = (look.padding()[1] - Size::file_album_margin()).max(0.0);
                if is_last {
                    *end = end.take().map(|end| end.lowered(more));
                }
                self.words(row.message, look.content_width(), is_last, end, parts);
                if is_last {
                    let text = parts.pop().map(|text| text.mb(more));
                    parts.extend(text);
                }
            }
        }
    }

    /// The file, the song or the voice message in `row`.
    fn file(&self, row: &FileRow<'_>, look: &Bubble, end: Option<End>) -> El {
        let (m, media, shown) = (row.message, row.media, row.file);
        let width = look.content_width();
        let picture = self.small_picture(media, Size::file_picture());
        let room = file::name_room(width, shown.press.is_some() && picture.is_some());
        let name = shown.name.as_ref();
        let name = name.map(|name| elided(name, |name| file::name_width(name) <= room));
        let bars = bars(&shown.waveform, file::most_bars(width));
        let corners = look.corners();
        let [over, under] = row.beside;
        let round = |corner: usize, beside: Beside| {
            let is_round = beside == Beside::Nothing && corners[corner] > Size::bubble_tail();
            PICTURE_CORNERS[usize::from(is_round)]
        };
        let [square, _] = PICTURE_CORNERS;
        let row = file::file(File {
            icon: shown.icon.path(),
            badge: shown.badge.map(Icon::path),
            picture: picture.as_ref().map(Image::pixels),
            loaded: self.loaded(m.id, media),
            name: name.as_deref().map_or(Name::Bars(&bars), Name::Called),
            note: &shown.note,
            is_unheard: media.is_unheard,
            press: shown.press,
            corners: [round(0, over), square, square, round(3, under)],
            here: shown.here,
            outgoing: m.outgoing,
            margins: [
                margin(over, Size::file_top()),
                margin(under, Size::file_bottom()),
            ],
            end,
        });
        let open = Action::MediaPress(m.id);
        pressable(row)
            .key(format!("file-{}", m.id))
            .label(t!("gui-open"))
            .on_press(run(open))
    }
}
