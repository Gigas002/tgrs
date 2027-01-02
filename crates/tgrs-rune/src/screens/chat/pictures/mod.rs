//! Pictures from one edge of their bubble to the other (`[chat] media = "edges"`), and those
//! without a bubble (`[chat] bare = "floating"`).

#[cfg(test)]
mod tests;

use rune::{El, Image, el};
use tgrs_app::{
    session::{
        Action,
        view_model::message::{
            AlbumTileVm, MediaVm, MessageVm,
            album::{self, Tiles},
            picture::{self, Place, Room, place},
        },
    },
    theme::chat::{Bare, MediaPlace},
};
use tgrs_core::model::MediaKind;
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::{button::pressable, message_time::time_on_picture, reveal::hidden},
    molecules::{
        bubble::Bubble,
        floating::{Floating, floating, large_emoji},
        photo::{Button, Photo, photo},
    },
    tokens::Size,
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
    /// The button on the picture of `media` in the message `id` that stops to load it, if it is
    /// being loaded.
    pub(super) fn stop_button(&self, id: i64, media: &MediaVm) -> Option<Button<'_>> {
        media.loading.and_then(|_| self.button_of(id, media))
    }

    /// The button on the picture of `media` in the message `id`.
    fn button_of(&self, id: i64, media: &MediaVm) -> Option<Button<'_>> {
        let icon = media.button()?.path();
        let loaded = self.loaded(id, media);
        Some(Button { icon, loaded })
    }

    /// Where the pictures of `m` are in a bubble with this `look`, which is as wide as they
    /// are; `None` if it has none, or the theme leaves them inside.
    pub(super) fn picture_place(&self, m: &MessageVm, look: &Bubble) -> Option<Place> {
        let chat = &self.settings.theme.chat;
        if chat.media != MediaPlace::Edges || m.bare || !m.has_pictures() {
            return None;
        }
        let widest = chat.media_max_width;
        let Some(media) = &m.media else {
            let gap = Size::picture_tile_gap();
            return Some(Place {
                size: self.album_places(&m.album, look.max_width, gap).size,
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
        let time = last.then(|| {
            let time = time_on_picture(&m.time, marks(m.read)).0.key("meta");
            if m.time_waits { hidden(time) } else { time }
        });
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
                let tiles = self.album_tiles(&m.album, place.size.0);
                let tiles = tiles.clip_corners(corners).key("album");
                el().child(tiles).children(time)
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
            is_unheard: m.media.as_ref().is_some_and(|media| media.is_unheard),
            time: &m.time,
            time_waits: m.time_waits,
            marks: marks(m.read),
            forwarded: m.forwarded.as_deref(),
            reply: m.reply.as_ref().map(|reply| self.reply_quote(m, reply)),
            button: self.to_react(m),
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
        (self.shown(shown), size.1)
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

    /// The pictures of an album, `width` wide.
    fn album_tiles(&self, tiles: &[AlbumTileVm], width: f32) -> El {
        let places = self.album_places(tiles, width, Size::picture_tile_gap());
        let shown = tiles.iter().zip(&places.tiles).map(|(tile, at)| {
            let place = Place {
                size: (at.width, at.height),
                covers: true,
            };
            let shown = self.shown(Shown {
                message_id: tile.message_id,
                media: &tile.media,
                place,
                corners: [0.0; 4],
                time: None,
            });
            shown.pin(Some(at.left), Some(at.top), None, None)
        });
        let (width, height) = places.size;
        el().w(width).h(height).children(shown)
    }

    /// One picture; a click opens what it is of.
    fn shown(&self, tile: Shown<'_>) -> El {
        let Shown {
            message_id, media, ..
        } = tile;
        let small = media.minithumbnail.as_deref();
        let small = small.and_then(|base64| self.preview(base64));
        let image = media.image.as_deref();
        let of_size = |size| image.and_then(|path| self.picture(path, size));
        let behind = (!tile.place.covers).then(|| small.clone().or_else(|| of_size(BEHIND)));
        let behind = behind.flatten();
        let seen = self.media_picture(media, tile.place.size, tile.place.covers);
        let round = media.kind == MediaKind::VideoNote;
        let shown = photo(Photo {
            pixels: seen.as_ref().map(|picture| &picture.pixels),
            behind: behind.as_ref().map(Image::pixels),
            size: tile.place.size,
            corners: tile.corners,
            is_sticker: media.is_sticker,
            button: self.button_of(message_id, media),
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
