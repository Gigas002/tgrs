//! Files, songs and voice messages as circles with their names (`[chat] files = "circle"`).

use gpui::{AnyElement, Context, Div, Pixels, Stateful, Window, div, img, prelude::*, px};
use tgrs_app::session::view_model::message::{
    MessageVm,
    file::{Beside, FileRow, bars, rows},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{label::width_of, message_time::time_at_end, selectable_text::End},
    molecules::{
        bubble::Bubble,
        file::{self, File, Name},
    },
    tokens::Size,
};

use super::{super::super::marks, part, shows_media};
use crate::app::TelegramApp;

/// How round the corners of a document's picture are, and those that are at a round corner of the
/// bubble.
const PICTURE_CORNERS: [Pixels; 2] = [px(4.0), px(12.0)];

/// The space between a file and what is `beside` it, which is `other` if that is no part of its
/// album.
fn margin(beside: Beside, other: Pixels) -> Option<Pixels> {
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
        &mut self,
        m: &MessageVm,
        look: &Bubble,
        others: [bool; 2],
        end: &mut Option<End>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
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
            let ends = ends.map(|end| {
                let time = time_at_end(m.time.clone(), marks(m.read)).element;
                let width = width_of(time, window, cx) - end.out.x;
                (end, width)
            });
            parts.push(self.file(row, look, ends, cx).into_any_element());
            if under == Beside::Words {
                // The time stays where it is, and the last text is a little higher
                let more = (look.padding()[1] - Size::file_album_margin()).max(px(0.0));
                if let Some(end) = end.as_mut().filter(|_| is_last) {
                    end.out.y += more;
                }
                self.words(row.message, look, is_last, end, &mut parts, cx);
                if is_last {
                    let text = parts.pop().map(|text| div().mb(more).child(text));
                    parts.extend(text.map(IntoElement::into_any_element));
                }
            }
        }
        parts
    }

    /// The file, the song or the voice message in `row`, and what it ends with and how wide that
    /// is.
    fn file(
        &mut self,
        row: &FileRow<'_>,
        look: &Bubble,
        end: Option<(End, Pixels)>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (m, media, shown) = (row.message, row.media, row.file);
        let most = file::most_bars(look.content_width());
        let name = match &shown.name {
            Some(name) => Name::Called(name.clone().into()),
            None => Name::Bars(bars(&shown.waveform, most)),
        };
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
            picture: self.small_picture(media).map(img),
            loaded: media.loading,
            name,
            note: shown.note.clone().into(),
            is_unheard: media.is_unheard,
            press: shown.press.map(Into::into),
            corners: [round(0, over), square, square, round(3, under)],
            here: shown.here,
            outgoing: m.outgoing,
            margins: [
                margin(over, Size::file_top()),
                margin(under, Size::file_bottom()),
            ],
            end,
        });
        let row = row.id(part("file", m.id)).cursor_pointer();
        shows_media(row, m.id, cx)
    }
}
