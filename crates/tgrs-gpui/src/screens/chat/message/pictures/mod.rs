//! Pictures from one edge of their bubble to the other (`[chat] media = "edges"`), and those
//! without a bubble (`[chat] bare = "floating"`).

use gpui::{Context, Div, Pixels, Stateful, Window, div, img, prelude::*, px};
use tgrs_app::{
    session::view_model::message::{
        AlbumTileVm, MediaVm, MessageVm,
        album::{self, Tiles},
        picture::{self, Place, Room, place},
    },
    theme::chat::{Bare, MediaPlace},
};
use tgrs_core::model::MediaKind;
use tgrs_gpui_ui::{
    atoms::{label::width_of, message_time::time_on_picture, reveal::hidden},
    molecules::{
        bubble::Bubble,
        floating::{Floating, floating, large_emoji},
        photo::{Button, Photo, photo},
    },
    tokens::{NightPalette as P, Size},
};

use super::{marks, part, shows_media};
use crate::app::TelegramApp;

/// The button on the picture of `media` that stops to load it, if it is being loaded.
pub(super) fn stop_button(media: &MediaVm) -> Option<Button> {
    media.loading.and_then(|_| button_of(media))
}

/// The button on the picture of `media`.
fn button_of(media: &MediaVm) -> Option<Button> {
    let icon = media.button()?.path();
    let loaded = media.loading;
    Some(Button { icon, loaded })
}

/// One picture, and what to do where it is.
struct Shown<'a> {
    message_id: i64,
    media: &'a MediaVm,
    place: Place,
    corners: [Pixels; 4],
    time: Option<Div>,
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
            let gap = Size::picture_tile_gap().into();
            return Some(Place {
                size: self.album_places(&m.album, bubble, gap).size,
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
        let time = last.then(|| {
            let time = time_on_picture(m.time.clone(), marks(m.read));
            if m.time_waits { hidden(time) } else { time }
        });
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
                let tiles = self.album_tiles(&m.album, place.size.0, corners, cx);
                div().relative().child(tiles).children(time)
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
        window: &mut Window,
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
            is_unheard: m.media.as_ref().is_some_and(|media| media.is_unheard),
            time: m.time.clone().into(),
            time_waits: m.time_waits,
            marks: marks(m.read),
            forwarded: m.forwarded.clone().map(Into::into),
            reply: reply.map(|reply| self.reply_quote(m, reply, cx)),
            button: self.to_react(m, window, cx),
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
        (self.shown(shown, cx), px(size.1))
    }

    /// Where the pictures of an album are in a bubble that gets as wide as `bubble`.
    pub(super) fn album_places(&self, tiles: &[AlbumTileVm], bubble: f32, gap: f32) -> Tiles {
        let chat = &self.settings.theme.chat;
        let sizes: Vec<_> = tiles.iter().map(|tile| tile.media.pixels).collect();
        let room = album::Room {
            widest: chat.media_max_width,
            bubble,
            gap,
        };
        album::tiles(&sizes, chat.albums, room)
    }

    /// The pictures of an album, `width` wide, with these `corners` around all of them.
    fn album_tiles(
        &mut self,
        tiles: &[AlbumTileVm],
        width: f32,
        corners: [Pixels; 4],
        cx: &mut Context<Self>,
    ) -> Div {
        let places = self.album_places(tiles, width, Size::picture_tile_gap().into());
        let (wide, high) = places.size;
        let mut shown = div().relative().w(px(wide)).h(px(high));
        for (tile, at) in tiles.iter().zip(places.tiles) {
            let tile = Shown {
                message_id: tile.message_id,
                media: &tile.media,
                place: Place {
                    size: (at.width, at.height),
                    covers: true,
                },
                corners: at.corners(corners, px(0.0)),
                time: None,
            };
            let place = div().absolute().left(px(at.left)).top(px(at.top));
            shown = shown.child(place.child(self.shown(tile, cx)));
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
        let small = small.and_then(|base64| self.preview(base64));
        let behind = (!tile.place.covers).then(|| small.map(img));
        let whole = self.media_picture(media, tile.place.size, tile.place.covers);
        let whole = if media.is_sticker && P::is_selected() {
            whole.map(|picture| self.tints.of(picture, P::selected_sticker()))
        } else {
            whole
        };
        let round = media.kind == MediaKind::VideoNote;
        let length = media.length.clone().filter(|_| !round);
        let shown = photo(Photo {
            picture: whole.map(img),
            behind,
            size: [px(width), px(height)],
            pixels: media.pixels,
            corners: tile.corners,
            is_sticker: media.is_sticker,
            button: button_of(media),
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
