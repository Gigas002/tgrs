//! Pictures from one edge of their bubble to the other (`[chat] media = "edges"`), and those
//! without a bubble (`[chat] bare = "floating"`).

use tgrs_app::{
    session::{
        Action,
        view_model::message::{
            AlbumTileVm, MediaVm, MessageVm,
            album::{self, Tile, Tiles},
            picture::{self, Room, place},
        },
    },
    theme::chat::{Bare, MediaPlace},
};
use tgrs_client::model::MediaKind;
use tgrs_xilem_ui::{
    arrange::{Item, Place, placed},
    atoms::{
        message_time::time_on_picture,
        pressable::{Fill, pressable},
    },
    molecules::{
        bubble::Bubble,
        floating::{Floating, floating as at_corners, large_emoji},
        photo::{Button, Fits, Photo, Spot, photo},
    },
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        kurbo::{Insets, Rect, Size},
        layout::{Length, UnitPoint},
        properties::Padding,
    },
    style::Style,
    view::{ZStackExt, sized_box, zstack},
};

use super::super::super::{Any, act, marks};
use super::{Part, media_picture, more_under_media, reply_quote, small};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// The place of a picture of `pixels` in a bubble with this `room`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct InBubble {
    pixels: (i32, i32),
    room: Room,
}

impl Fits for InBubble {
    fn spot(&self, least: f64) -> Spot {
        // The bubble is as wide as what is in it needs already
        let least = least as f32;
        let room = Room {
            time: least,
            others: self.room.others.map(|_| least),
            ..self.room
        };
        let place = place(self.pixels, room);
        Spot {
            size: Size::new(place.size.0.into(), place.size.1.into()),
            covers: place.covers,
        }
    }
}

/// One picture, and what to do where it is.
struct Shown<'a, F> {
    message_id: i64,
    media: &'a MediaVm,
    fits: F,
    corners: [f64; 4],
    time: Option<Any>,
}

/// Where the pictures of an album are in a bubble that gets as wide as `bubble`.
pub(super) fn album_places(s: &AppState, tiles: &[AlbumTileVm], bubble: f64, gap: f32) -> Tiles {
    let chat = &s.settings.theme.chat;
    let sizes: Vec<_> = tiles.iter().map(|tile| tile.media.pixels).collect();
    let room = album::Room {
        widest: chat.media_max_width,
        bubble: bubble as f32,
        gap,
    };
    album::tiles(&sizes, chat.albums, room)
}

/// The place of one of them.
pub(super) fn place_of(tile: &Tile) -> Rect {
    let (left, top) = (f64::from(tile.left), f64::from(tile.top));
    let (right, bottom) = (left + f64::from(tile.width), top + f64::from(tile.height));
    Rect::new(left, top, right, bottom)
}

/// The look of the bubble of `m` with its pictures at the edges of it; `None` if it has none, or
/// the theme leaves them inside.
pub(super) fn covered(s: &AppState, m: &MessageVm, look: Bubble) -> Option<Bubble> {
    let chat = &s.settings.theme.chat;
    let shown = chat.media == MediaPlace::Edges && !m.bare && m.has_pictures();
    let widest = |album: &[AlbumTileVm]| {
        if album.is_empty() {
            return look.max_width.min(chat.media_max_width.into());
        }
        let gap = s.theme.spacing.picture_tile_gap as f32;
        album_places(s, album, look.max_width, gap).size.0.into()
    };
    shown.then(|| Bubble {
        max_width: widest(&m.album),
        covered: !m.has_more_over_media() && !more_under_media(s, m),
        ..look
    })
}

/// The pictures of `m` in a bubble with this `look`: the `first` in it, the `last`, or both.
pub(super) fn pictures(
    s: &mut AppState,
    m: &MessageVm,
    look: &Bubble,
    [first, last]: [bool; 2],
    theme: Theme,
) -> Part {
    let sizes = theme.spacing;
    let [top_left, top_right, bottom_right, bottom_left] = look.corners(&theme);
    let round = |radius, shown: bool| if shown { radius } else { 0.0 };
    let corners = [
        round(top_left, first),
        round(top_right, first),
        round(bottom_right, last),
        round(bottom_left, last),
    ];
    let time = last.then(|| time_on_picture(&m.time, marks(m.read), shows_time(s, m), theme));
    let shown = match &m.media {
        Some(media) => {
            let most = look.max_width as f32;
            let room = Room {
                bubble: most,
                widest: most,
                time: 0.0,
                others: (!look.covered).then_some(0.0),
            };
            let picture = Shown {
                message_id: m.id,
                media,
                fits: InBubble {
                    pixels: media.pixels,
                    room,
                },
                corners,
                time: time.map(WidgetView::boxed),
            };
            shown(s, picture, theme)
        }
        None => {
            let margin = Padding::all(Length::px(sizes.picture_time_margin));
            let time = time.map(|time| {
                let time = sized_box(time).padding(margin);
                time.alignment(UnitPoint::BOTTOM_RIGHT)
            });
            let tiles = album_tiles(s, &m.album, look.max_width, corners, theme);
            zstack((tiles, time)).boxed()
        }
    };
    let [x, y] = look.padding(&theme);
    let beside = |edge: bool| {
        if edge {
            -y
        } else {
            sizes.picture_gap - sizes.part_gap
        }
    };
    let around = Insets::new(-x, beside(first), -x, beside(last));
    Item::new(Place::Whole, shown).around(around)
}

/// The time on the picture of `m`, or beside that, is seen.
fn shows_time(s: &AppState, m: &MessageVm) -> bool {
    !m.time_waits || s.pointed == Some(m.id)
}

/// `m` has no bubble, and its time is at the corner of its picture.
pub(super) fn floats(s: &AppState, m: &MessageVm) -> bool {
    m.bare && s.settings.theme.chat.bare == Bare::Floating
}

/// The picture of such an `m`, or its emoji, with what else is told of it; `widest` wide at most.
pub(super) fn floating(s: &mut AppState, m: &MessageVm, widest: f64, theme: Theme) -> Part {
    let (shown, size) = match &m.media {
        Some(media) => without_bubble(s, m.id, media, widest, theme),
        None => {
            let (shown, size) = large_emoji(&m.emoji, m.outgoing, theme);
            (shown.boxed(), size)
        }
    };
    let reply = m.reply.as_ref();
    let from = m.forwarded.as_deref();
    let around = Floating {
        size,
        widest,
        outgoing: m.outgoing,
        length: m.media.as_ref().and_then(|media| media.length.as_deref()),
        is_unheard: m.media.as_ref().is_some_and(|media| media.is_unheard),
        time: &m.time,
        shows_time: shows_time(s, m),
        marks: marks(m.read),
        forwarded: from.map(|from| (from, small(theme.spacing.quote_text).bold())),
        reply: reply.map(|reply| reply_quote(s, m, reply, theme)),
    };
    Item::new(Place::Start, at_corners(shown, around, theme))
}

/// How wide the picture of such an `m` is, or its emoji.
pub(super) fn width(m: &MessageVm, widest: f64, theme: Theme) -> f64 {
    let size = match &m.media {
        Some(media) => size_without_bubble(media, widest, theme),
        None => large_emoji::<AppState>(&m.emoji, m.outgoing, theme).1,
    };
    size.width
}

/// How large the picture of a message without a bubble is.
fn size_without_bubble(media: &MediaVm, widest: f64, theme: Theme) -> Size {
    if media.kind == MediaKind::VideoNote {
        let side = theme.spacing.round_video_size.min(widest);
        return Size::new(side, side);
    }
    let most = theme.spacing.sticker_size.min(widest);
    let (wide, high) = picture::floating(media.pixels, most as f32);
    Size::new(wide.into(), high.into())
}

/// The picture of a message without a bubble, and how large it is.
fn without_bubble(
    s: &mut AppState,
    message_id: i64,
    media: &MediaVm,
    widest: f64,
    theme: Theme,
) -> (Any, Size) {
    let size = size_without_bubble(media, widest, theme);
    let corner = if media.kind == MediaKind::VideoNote {
        size.width / 2.0
    } else {
        0.0
    };
    let tile = Shown {
        message_id,
        media,
        fits: Spot { size, covers: true },
        corners: [corner; 4],
        time: None,
    };
    (shown(s, tile, theme), size)
}

/// The pictures of an album, `width` wide, with these `corners` around all of them.
fn album_tiles(
    s: &mut AppState,
    tiles: &[AlbumTileVm],
    width: f64,
    corners: [f64; 4],
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let places = album_places(s, tiles, width, theme.spacing.picture_tile_gap as f32);
    let shown = tiles.iter().zip(&places.tiles).map(|(tile, at)| {
        let place = place_of(at);
        let tile = Shown {
            message_id: tile.message_id,
            media: &tile.media,
            fits: Spot {
                size: place.size(),
                covers: true,
            },
            corners: at.corners(corners, 0.0),
            time: None,
        };
        (place, shown(s, tile, theme))
    });
    let shown = shown.collect::<Vec<_>>();
    let (wide, high) = places.size;
    placed(Size::new(wide.into(), high.into()), shown)
}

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

/// One picture; a press on it opens what it is of.
fn shown<F: Fits>(s: &mut AppState, tile: Shown<'_, F>, theme: Theme) -> Any {
    let Shown {
        message_id, media, ..
    } = tile;
    let small = media.minithumbnail.as_deref();
    let small = small.and_then(|base64| s.preview(base64));
    let round = media.kind == MediaKind::VideoNote;
    // It may still become wider with what else is in its bubble, by a little
    let Spot { size, covers } = tile.fits.spot(0.0);
    let size = (size.width as f32, size.height as f32);
    let picture = Photo {
        picture: media_picture(s, media, size, covers),
        behind: small,
        fits: tile.fits,
        corners: tile.corners,
        is_sticker: media.is_sticker,
        button: button_of(media),
        length: media.length.clone().filter(|_| !round),
        time: tile.time,
    };
    let open = Action::MediaPress(message_id);
    let open = media.opens_externally.then(|| act(open));
    pressable(photo(picture, theme), Fill::NONE, open).boxed()
}
