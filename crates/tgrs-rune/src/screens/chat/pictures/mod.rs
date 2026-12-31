//! Pictures from one edge of their bubble to the other (`[chat] media = "edges"`), and those
//! without a bubble (`[chat] bare = "floating"`).

#[cfg(test)]
mod tests;

use rune::{El, Image, col, el, row};
use tgrs_app::{
    session::{
        Action,
        view_model::message::{
            AlbumTileVm, MediaVm, MessageVm,
            picture::{self, Place, Room, place},
        },
    },
    theme::chat::{Bare, MediaPlace},
};
use tgrs_assets::Icon;
use tgrs_core::model::MediaKind;
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::{button::pressable, message_time::time_on_picture},
    molecules::{
        bubble::Bubble,
        floating::{Floating, floating, large_emoji},
        photo::{Photo, photo},
    },
    tokens::{NightPalette as P, Size},
};

use super::super::marks;
use crate::app::{TelegramApp, run};

/// How large the picture is that is seen behind one that doesn't cover its place.
const BEHIND: f32 = 20.0;

/// One picture, and what to do where it is.
struct Shown<'a> {
    message_id: i64,
    media: &'a MediaVm,
    place: Place,
    corners: [f32; 4],
    time: Option<El>,
}

impl TelegramApp {
    /// Where the pictures of `m` are in a bubble with this `look`, which is as wide as they
    /// are; `None` if it has none, or the theme leaves them inside.
    pub(super) fn picture_place(&self, m: &MessageVm, look: &Bubble) -> Option<Place> {
        let chat = &self.settings.theme.chat;
        if chat.media != MediaPlace::Edges || m.bare || !m.has_pictures() {
            return None;
        }
        let widest = chat.media_max_width;
        let Some(media) = &m.media else {
            return Some(Place {
                size: (look.max_width.min(widest), 0.0),
                covers: true,
            });
        };
        let under = self.has_more_under_media(m);
        let time = time_on_picture(&m.time, marks(m.read)).1;
        let others = (under || m.has_more_over_media()).then(|| {
            let [x, _] = look.padding();
            let runs = Self::text_runs(m);
            let text = self.text_of(m, &runs, look.content_width());
            text.width() + 2.0 * x
        });
        let room = Room {
            bubble: look.max_width,
            widest,
            time: time + 2.0 * Size::picture_time_margin(),
            others,
        };
        Some(place(media.pixels, room))
    }

    /// The pictures of `m` at their `place` in a bubble with this `look`: the `first` in it,
    /// the `last`, or both.
    pub(super) fn pictures(
        &self,
        m: &MessageVm,
        look: &Bubble,
        place: Place,
        [first, last]: [bool; 2],
    ) -> El {
        let [top_left, top_right, bottom_right, bottom_left] = look.corners();
        let round = |radius: f32, shown: bool| if shown { radius } else { 0.0 };
        let corners = [
            round(top_left, first),
            round(top_right, first),
            round(bottom_right, last),
            round(bottom_left, last),
        ];
        let time = last.then(|| time_on_picture(&m.time, marks(m.read)).0.key("meta"));
        let shown = match &m.media {
            Some(media) => self.shown(Shown {
                message_id: m.id,
                media,
                place,
                corners,
                time,
            }),
            None => {
                let margin = Some(Size::picture_time_margin());
                let time = time.map(|time| time.pin(None, None, margin, margin));
                let rows = self.album_rows(&m.album, place.size.0);
                let rows = rows.clip_corners(corners).key("album");
                el().child(rows).children(time)
            }
        };
        let [x, y] = look.padding();
        let beside = |edge: bool| {
            if edge {
                -y
            } else {
                Size::picture_gap() - Size::part_gap()
            }
        };
        shown.mx(-x).mt(beside(first)).mb(beside(last))
    }

    /// `m` has no bubble, and its time is at the corner of its picture.
    pub(super) fn floats(&self, m: &MessageVm) -> bool {
        m.bare && self.settings.theme.chat.bare == Bare::Floating
    }

    /// The picture of such an `m`, or its emoji, with what else is told of it; `widest` wide at
    /// most.
    pub(super) fn floating(&self, m: &MessageVm, widest: f32) -> El {
        let (shown, height) = match &m.media {
            Some(media) => self.without_bubble(m.id, media, widest),
            None => large_emoji(&m.emoji, m.outgoing),
        };
        let length = m.media.as_ref().and_then(|media| media.length.as_deref());
        let around = Floating {
            height,
            outgoing: m.outgoing,
            length,
            time: &m.time,
            marks: marks(m.read),
            forwarded: m.forwarded.as_deref(),
            reply: m.reply.as_ref().map(|reply| self.reply_quote(m, reply)),
        };
        floating(shown, around)
    }

    /// The picture of a message without a bubble, and how high it is.
    fn without_bubble(&self, message_id: i64, media: &MediaVm, widest: f32) -> (El, f32) {
        let round = media.kind == MediaKind::VideoNote;
        let (size, corner) = if round {
            let side = Size::round_video_size().min(widest);
            ((side, side), side / 2.0)
        } else {
            let most = Size::sticker_size().min(widest);
            (picture::floating(media.pixels, most), 0.0)
        };
        let shown = Shown {
            message_id,
            media,
            place: Place { size, covers: true },
            corners: [corner; 4],
            time: None,
        };
        // A color over a sticker would be over the holes in it, too
        let colored = round && P::is_selected();
        (P::in_message(colored, || self.shown(shown)), size.1)
    }

    /// The pictures of an album, each row of them `width` wide.
    fn album_rows(&self, rows: &[Vec<AlbumTileVm>], width: f32) -> El {
        let gap = Size::picture_tile_gap();
        let rows = rows.iter().enumerate().map(|(at, tiles)| {
            let gaps = gap * tiles.len().saturating_sub(1) as f32;
            let all: f32 = tiles.iter().map(|tile| tile.width).sum();
            let scale = (width - gaps).max(1.0) / all.max(1.0);
            let tiles = tiles.iter().map(|tile| {
                let place = Place {
                    size: (tile.width * scale, tile.height * scale),
                    covers: true,
                };
                self.shown(Shown {
                    message_id: tile.message_id,
                    media: &tile.media,
                    place,
                    corners: [0.0; 4],
                    time: None,
                })
            });
            row()
                .gap(gap)
                .children(tiles)
                .key(format!("album-row-{at}"))
        });
        col().gap(gap).children(rows)
    }

    /// One picture; a click opens what it is of.
    fn shown(&self, tile: Shown<'_>) -> El {
        let Shown {
            message_id, media, ..
        } = tile;
        let small = media.minithumbnail.as_deref();
        let small = small.and_then(|base64| self.minithumbnail(base64));
        let image = media.image.as_deref();
        let of_size = |size| image.and_then(|path| self.picture(path, size));
        let behind = (!tile.place.covers).then(|| small.clone().or_else(|| of_size(BEHIND)));
        let behind = behind.flatten();
        let seen = self.media_picture(media, tile.place.size, tile.place.covers);
        let round = media.kind == MediaKind::VideoNote;
        let video = round || media.kind == MediaKind::Video;
        let shown = photo(Photo {
            pixels: seen.as_ref().map(|picture| &picture.pixels),
            behind: behind.as_ref().map(Image::pixels),
            size: tile.place.size,
            corners: tile.corners,
            play: video.then(|| Icon::Play.path()),
            length: media.length.as_deref().filter(|_| !round),
            time: tile.time,
        });
        let shown = shown.children(seen.and_then(|picture| picture.coming));
        let open = Action::MediaPress(message_id);
        let shown = if media.opens_externally {
            let shown = pressable(shown).label(t!("gui-open"));
            shown.on_press(run(open))
        } else {
            shown
        };
        shown.key(format!("picture-{message_id}"))
    }
}
