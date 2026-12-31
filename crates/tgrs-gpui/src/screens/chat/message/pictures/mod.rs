//! Pictures from one edge of their bubble to the other (`[chat] media = "edges"`), and those
//! without a bubble (`[chat] bare = "floating"`).

use gpui::{Context, Div, Pixels, Stateful, Window, div, img, prelude::*, px};
use tgrs_app::{
    session::view_model::message::{
        AlbumTileVm, MediaVm, MessageVm,
        picture::{self, Place, Room, place},
    },
    theme::chat::{Bare, MediaPlace},
};
use tgrs_assets::Icon;
use tgrs_core::model::MediaKind;
use tgrs_gpui_ui::{
    atoms::{label::width_of, message_time::time_on_picture},
    molecules::{
        bubble::Bubble,
        floating::{Floating, floating, large_emoji},
        photo::{Photo, photo},
    },
    tokens::{NightPalette as P, Size},
};

use super::{marks, part, shows_media};
use crate::app::TelegramApp;

#[cfg(test)]
mod tests;

/// One picture, and what to do where it is.
struct Shown<'a> {
    message_id: i64,
    media: &'a MediaVm,
    place: Place,
    corners: [Pixels; 4],
    time: Option<Div>,
}

/// The corners of the tile `at` in its row, of those of an album: only the outer ones are round.
fn tile_corners(
    corners: [Pixels; 4],
    (row, rows): (usize, usize),
    (at, tiles): (usize, usize),
) -> [Pixels; 4] {
    let (top, bottom) = (row == 0, row + 1 == rows);
    let (left, right) = (at == 0, at + 1 == tiles);
    let round = [top && left, top && right, bottom && right, bottom && left];
    std::array::from_fn(|corner| {
        if round[corner] {
            corners[corner]
        } else {
            px(0.0)
        }
    })
}

impl TelegramApp {
    /// Where the pictures of `m` are in a bubble with this `look`, which is as wide as they
    /// are; `None` if it has none, or the theme leaves them inside.
    pub(super) fn picture_place(
        &self,
        m: &MessageVm,
        look: &Bubble,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Place> {
        let chat = &self.settings.theme.chat;
        if chat.media != MediaPlace::Edges || m.bare || !m.has_pictures() {
            return None;
        }
        let widest = chat.media_max_width;
        let bubble = f32::from(look.max_width);
        let Some(media) = &m.media else {
            return Some(Place {
                size: (bubble.min(widest), 0.0),
                covers: true,
            });
        };
        let time = width_of(time_on_picture(m.time.clone(), marks(m.read)), window, cx);
        let more = self.has_more_under_media(m) || m.has_more_over_media();
        let others = more.then(|| {
            let [x, _] = look.padding();
            let text = self.text_of(m, look.content_width());
            f32::from(text.width(window) + x * 2.0)
        });
        let room = Room {
            bubble,
            widest,
            time: f32::from(time + Size::picture_time_margin() * 2.0),
            others,
        };
        Some(place(media.pixels, room))
    }

    /// The pictures of `m` at their `place` in a bubble with this `look`: the `first` in it,
    /// the `last`, or both.
    pub(super) fn pictures(
        &mut self,
        m: &MessageVm,
        look: &Bubble,
        place: Place,
        [first, last]: [bool; 2],
        cx: &mut Context<Self>,
    ) -> Div {
        let [top_left, top_right, bottom_right, bottom_left] = look.corners();
        let round = |radius, shown: bool| if shown { radius } else { px(0.0) };
        let corners = [
            round(top_left, first),
            round(top_right, first),
            round(bottom_right, last),
            round(bottom_left, last),
        ];
        let time = last.then(|| time_on_picture(m.time.clone(), marks(m.read)));
        let shown = match &m.media {
            Some(media) => div().child(self.shown(
                Shown {
                    message_id: m.id,
                    media,
                    place,
                    corners,
                    time,
                },
                cx,
            )),
            None => {
                let margin = Size::picture_time_margin();
                let time = time.map(|time| time.absolute().right(margin).bottom(margin));
                let rows = self.album_rows(&m.album, place.size.0, corners, cx);
                div().relative().child(rows).children(time)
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
    pub(super) fn floating(
        &mut self,
        m: &MessageVm,
        widest: Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let (shown, height) = match &m.media {
            Some(media) => {
                let (shown, height) = self.without_bubble(m.id, media, widest, cx);
                (shown.into_any_element(), height)
            }
            None => {
                let (shown, height) = large_emoji(&m.emoji, m.outgoing);
                (shown.into_any_element(), height)
            }
        };
        let length = m.media.as_ref().and_then(|media| media.length.clone());
        let reply = m.reply.as_ref();
        let around = Floating {
            height,
            outgoing: m.outgoing,
            length: length.map(Into::into),
            time: m.time.clone().into(),
            marks: marks(m.read),
            forwarded: m.forwarded.clone().map(Into::into),
            reply: reply.map(|reply| self.reply_quote(m, reply, cx)),
        };
        floating(shown, around)
    }

    /// The picture of a message without a bubble, and how high it is.
    fn without_bubble(
        &mut self,
        message_id: i64,
        media: &MediaVm,
        widest: Pixels,
        cx: &mut Context<Self>,
    ) -> (Stateful<Div>, Pixels) {
        let round = media.kind == MediaKind::VideoNote;
        let (size, corner) = if round {
            let side = f32::from(Size::round_video_size().min(widest));
            ((side, side), side / 2.0)
        } else {
            let most = Size::sticker_size().min(widest);
            (picture::floating(media.pixels, most.into()), 0.0)
        };
        let shown = Shown {
            message_id,
            media,
            place: Place { size, covers: true },
            corners: [px(corner); 4],
            time: None,
        };
        // A color over a sticker would be over the holes in it, too
        let colored = round && P::is_selected();
        let shown = P::in_message(colored, || self.shown(shown, cx));
        (shown, px(size.1))
    }

    /// The pictures of an album, each row of them `width` wide.
    fn album_rows(
        &mut self,
        rows: &[Vec<AlbumTileVm>],
        width: f32,
        corners: [Pixels; 4],
        cx: &mut Context<Self>,
    ) -> Div {
        let gap = Size::picture_tile_gap();
        let mut shown = div().flex().flex_col().gap(gap);
        for (row, tiles) in rows.iter().enumerate() {
            let gaps = f32::from(gap) * tiles.len().saturating_sub(1) as f32;
            let all: f32 = tiles.iter().map(|tile| tile.width).sum();
            let scale = (width - gaps).max(1.0) / all.max(1.0);
            let mut line = div().flex().gap(gap);
            for (at, tile) in tiles.iter().enumerate() {
                let place = Place {
                    size: (tile.width * scale, tile.height * scale),
                    covers: true,
                };
                let tile = Shown {
                    message_id: tile.message_id,
                    media: &tile.media,
                    place,
                    corners: tile_corners(corners, (row, rows.len()), (at, tiles.len())),
                    time: None,
                };
                line = line.child(self.shown(tile, cx));
            }
            shown = shown.child(line);
        }
        shown
    }

    /// One picture; a click opens what it is of.
    fn shown(&mut self, tile: Shown<'_>, cx: &mut Context<Self>) -> Stateful<Div> {
        let Shown {
            message_id, media, ..
        } = tile;
        let (width, height) = tile.place.size;
        let small = media.minithumbnail.as_deref();
        let small = small.and_then(|base64| self.minithumbnail(base64));
        let behind = (!tile.place.covers).then(|| small.clone().map(img));
        let whole = media.image.clone().map(img);
        let round = media.kind == MediaKind::VideoNote;
        let video = round || media.kind == MediaKind::Video;
        let length = media.length.clone().filter(|_| !round);
        let shown = photo(Photo {
            picture: whole.or_else(|| small.map(img)),
            behind,
            size: [px(width), px(height)],
            pixels: media.pixels,
            corners: tile.corners,
            play: video.then(|| Icon::Play.path()),
            length: length.map(Into::into),
            time: tile.time,
        });
        let shown = shown.id(part("picture", message_id));
        if media.opens_externally {
            shows_media(shown.cursor_pointer(), message_id, cx)
        } else {
            shown
        }
    }
}
