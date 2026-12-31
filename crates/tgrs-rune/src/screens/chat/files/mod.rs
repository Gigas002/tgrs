//! Files, songs and voice messages as circles with their names (`[chat] files = "circle"`).

#[cfg(test)]
mod tests;

use rune::{El, Image};
use tgrs_app::session::{
    Action, MessageOp,
    view_model::message::{
        MediaVm, MessageVm,
        file::{FileVm, bars, elided},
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

impl TelegramApp {
    /// The file, the song or the voice message in `m`, with `others` over and under it.
    pub(super) fn file(
        &self,
        m: &MessageVm,
        look: &Bubble,
        (media, shown): (&MediaVm, &FileVm),
        others: [bool; 2],
        end: Option<End>,
    ) -> El {
        let width = look.content_width();
        let picture = self.small_picture(m.id, media, Size::file_picture());
        let room = file::name_room(width, shown.press.is_some() && picture.is_some());
        let name = shown.name.as_ref();
        let name = name.map(|name| elided(name, |name| file::name_width(name) <= room));
        let bars = bars(&shown.waveform, file::most_bars(width));
        let corners = look.corners();
        let round = |corner: usize, others: bool| {
            let is_round = !others && corners[corner] > Size::bubble_tail();
            PICTURE_CORNERS[usize::from(is_round)]
        };
        let [square, _] = PICTURE_CORNERS;
        let row = file::file(File {
            icon: shown.icon.path(),
            badge: shown.to_download.then(|| Icon::DownloadArrow.path()),
            picture: picture.as_ref().map(Image::pixels),
            name: name.as_deref().map_or(Name::Bars(&bars), Name::Called),
            note: &shown.note,
            press: shown.press,
            corners: [round(0, others[0]), square, square, round(3, others[1])],
            here: shown.icon != Icon::DownloadArrow,
            outgoing: m.outgoing,
            others,
            end,
        });
        let open = Action::Message(MessageOp::OpenMedia, m.id);
        pressable(row)
            .key("file")
            .label(t!("gui-open"))
            .on_press(run(open))
    }
}
