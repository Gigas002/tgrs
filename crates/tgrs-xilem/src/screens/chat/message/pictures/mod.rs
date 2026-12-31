//! Pictures from one edge of their bubble to the other (`[chat] media = "edges"`), and those
//! without a bubble (`[chat] bare = "floating"`).

use tgrs_app::{
    session::{
        Action,
        view_model::message::{
            AlbumTileVm, MediaVm, MessageVm,
            picture::{self, Room, place},
        },
    },
    theme::chat::{Bare, MediaPlace},
};
use tgrs_assets::Icon;
use tgrs_client::model::MediaKind;
use tgrs_xilem_ui::{
    arrange::{Item, Place, column},
    atoms::{
        message_time::time_on_picture,
        pressable::{Fill, pressable},
    },
    molecules::{
        bubble::Bubble,
        floating::{Floating, floating as at_corners, large_emoji},
        photo::{Fits, Photo, Spot, photo},
    },
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        kurbo::{Insets, Size},
        layout::{Length, UnitPoint},
        properties::Padding,
    },
    style::Style,
    view::{ZStackExt, flex_row, sized_box, zstack},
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

/// The corners of the tile `at` in its row, of those of an album: only the outer ones are round.
fn tile_corners(
    corners: [f64; 4],
    (row, rows): (usize, usize),
    (at, tiles): (usize, usize),
) -> [f64; 4] {
    let (top, bottom) = (row == 0, row + 1 == rows);
    let (left, right) = (at == 0, at + 1 == tiles);
    let round = [top && left, top && right, bottom && right, bottom && left];
    std::array::from_fn(|corner| if round[corner] { corners[corner] } else { 0.0 })
}

/// The look of the bubble of `m` with its pictures at the edges of it; `None` if it has none, or
/// the theme leaves them inside.
pub(super) fn covered(s: &AppState, m: &MessageVm, look: Bubble) -> Option<Bubble> {
    let chat = &s.settings.theme.chat;
    let shown = chat.media == MediaPlace::Edges && !m.bare && m.has_pictures();
    shown.then(|| Bubble {
        max_width: look.max_width.min(chat.media_max_width.into()),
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
    let time = last.then(|| time_on_picture(&m.time, marks(m.read), theme));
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
            let rows = album_rows(s, &m.album, look.max_width, corners, theme);
            zstack((rows, time)).boxed()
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
        time: &m.time,
        marks: marks(m.read),
        forwarded: from.map(|from| (from, small(theme.spacing.quote_text).bold())),
        reply: reply.map(|reply| reply_quote(s, m, reply, theme)),
    };
    Item::new(Place::Start, at_corners(shown, around, theme))
}

/// The picture of a message without a bubble, and how large it is.
fn without_bubble(
    s: &mut AppState,
    message_id: i64,
    media: &MediaVm,
    widest: f64,
    theme: Theme,
) -> (Any, Size) {
    let round = media.kind == MediaKind::VideoNote;
    let (size, corner) = if round {
        let side = theme.spacing.round_video_size.min(widest);
        (Size::new(side, side), side / 2.0)
    } else {
        let most = theme.spacing.sticker_size.min(widest);
        let (wide, high) = picture::floating(media.pixels, most as f32);
        (Size::new(wide.into(), high.into()), 0.0)
    };
    let tile = Shown {
        message_id,
        media,
        fits: Spot { size, covers: true },
        corners: [corner; 4],
        time: None,
    };
    // A color over a sticker would be over the holes in it, too
    let in_selected = theme.in_selected && round;
    let theme = Theme {
        in_selected,
        ..theme
    };
    (shown(s, tile, theme), size)
}

/// The pictures of an album, each row of them `width` wide.
fn album_rows(
    s: &mut AppState,
    rows: &[Vec<AlbumTileVm>],
    width: f64,
    corners: [f64; 4],
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let gap = theme.spacing.picture_tile_gap;
    let lines = rows.iter().enumerate().map(|(row, tiles)| {
        let gaps = gap * tiles.len().saturating_sub(1) as f64;
        let all: f32 = tiles.iter().map(|tile| tile.width).sum();
        let scale = (width - gaps).max(1.0) / f64::from(all.max(1.0));
        let tiles = tiles.iter().enumerate().map(|(at, tile)| {
            let size = Size::new(tile.width.into(), tile.height.into()) * scale;
            let tile = Shown {
                message_id: tile.message_id,
                media: &tile.media,
                fits: Spot { size, covers: true },
                corners: tile_corners(corners, (row, rows.len()), (at, tiles.len())),
                time: None,
            };
            shown(s, tile, theme)
        });
        let line = flex_row(tiles.collect::<Vec<_>>()).gap(Length::px(gap));
        Item::new(Place::Start, line)
    });
    let lines = lines.collect();
    column(gap, lines)
}

/// One picture; a press on it opens what it is of.
fn shown<F: Fits>(s: &mut AppState, tile: Shown<'_, F>, theme: Theme) -> Any {
    let Shown {
        message_id, media, ..
    } = tile;
    let small = media.minithumbnail.as_deref();
    let small = small.and_then(|base64| s.minithumbnail(base64));
    let round = media.kind == MediaKind::VideoNote;
    let video = round || media.kind == MediaKind::Video;
    // It may still become wider with what else is in its bubble, by a little
    let Spot { size, covers } = tile.fits.spot(0.0);
    let size = (size.width as f32, size.height as f32);
    let picture = Photo {
        picture: media_picture(s, media, size, covers),
        behind: small,
        fits: tile.fits,
        corners: tile.corners,
        play: video.then(|| Icon::Play.path()),
        length: media.length.clone().filter(|_| !round),
        time: tile.time,
    };
    let open = Action::MediaPress(message_id);
    let open = media.opens_externally.then(|| act(open));
    pressable(photo(picture, theme), Fill::NONE, open).boxed()
}
