//! Files, songs and voice messages as circles with their names (`[chat] files = "circle"`).

use gpui::{Context, Div, Pixels, Stateful, prelude::*, px};
use tgrs_app::session::view_model::message::{
    MediaVm, MessageVm,
    file::{FileVm, bars},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::selectable_text::End,
    molecules::{
        bubble::Bubble,
        file::{self, File, Name},
    },
    tokens::Size,
};

use super::{part, shows_media};
use crate::app::TelegramApp;

/// How round the corners of a document's picture are, and those that are at a round corner of the
/// bubble.
const PICTURE_CORNERS: [Pixels; 2] = [px(4.0), px(12.0)];

impl TelegramApp {
    /// The file, the song or the voice message in `m`, with `others` over and under it, and what
    /// it ends with and how wide that is.
    pub(super) fn file(
        &mut self,
        m: &MessageVm,
        look: &Bubble,
        (media, shown): (&MediaVm, &FileVm),
        others: [bool; 2],
        end: Option<(End, Pixels)>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let most = file::most_bars(look.content_width());
        let name = match &shown.name {
            Some(name) => Name::Called(name.clone().into()),
            None => Name::Bars(bars(&shown.waveform, most)),
        };
        let corners = look.corners();
        let round = |corner: usize, others: bool| {
            let is_round = !others && corners[corner] > Size::bubble_tail();
            PICTURE_CORNERS[usize::from(is_round)]
        };
        let [square, _] = PICTURE_CORNERS;
        let row = file::file(File {
            icon: shown.icon.path(),
            badge: shown.to_download.then(|| Icon::DownloadArrow.path()),
            picture: self.small_picture(m.id, media),
            name,
            note: shown.note.clone().into(),
            press: shown.press.map(Into::into),
            corners: [round(0, others[0]), square, square, round(3, others[1])],
            here: shown.icon != Icon::DownloadArrow,
            outgoing: m.outgoing,
            others,
            end,
        });
        let row = row.id(part("file", m.id)).cursor_pointer();
        shows_media(row, m.id, cx)
    }
}
