//! What has no bubble, with the time at its corner: a sticker, a round video message or a few
//! emoji.

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{
        kurbo::{Insets, Size},
        layout::{Dim, Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{ZStackExt, flex_row, sized_box, zstack},
};

use crate::{
    arrange::{Item, Place, column},
    atoms::{
        line::{emoji_letter, line},
        message_time::{Marks, length_on_chat, pill_height, time_on_chat},
    },
    bubble::{Shape, bubble},
    tokens::{Face, Theme},
};

/// Between a sticker and what is beside it.
const BESIDE: f64 = 6.0;
/// How far the time beside a round video message is over it.
const OVER: f64 = 34.0;
/// How far the time and the length of one are from its lower edge, the length from its left, and
/// the time from what is over it.
const MARGIN: f64 = 4.0;
/// Corners of the panel beside it.
const RADIUS: f64 = 6.0;
/// Around a line in that: at its left and its right, and over and under it.
const LINE: Insets = Insets::new(6.0, 6.0, 11.0, 6.0);
/// How large an emoji's letter is that fills a space 1 wide.
const EMOJI: f64 = 0.8;
/// Around each of some emoji, and between them.
const EMOJI_GAP: f64 = 2.0;

/// What is at the corners of a picture without a bubble.
pub struct Floating<'a, State: 'static> {
    /// How large it is.
    pub size: Size,
    /// How wide it is at most with what is beside it.
    pub widest: f64,
    /// The user's own: the time is over it, and not beside it.
    pub outgoing: bool,
    /// How long it is, if it is a round video message.
    pub length: Option<&'a str>,
    /// Nobody has played that: a dot is after its length.
    pub is_unheard: bool,
    /// The time of the message.
    pub time: &'a str,
    /// That is seen; its room is there without that, too.
    pub shows_time: bool,
    /// The check marks after that.
    pub marks: Option<Marks>,
    /// Who the message is forwarded from, and in which font that is.
    pub forwarded: Option<(&'a str, Face)>,
    /// What it is a reply to.
    pub reply: Option<Item<State>>,
}

/// Nothing, this high.
fn strut<State: 'static>(height: f64) -> impl WidgetView<State> + use<State> {
    zstack::<State, (), _>(()).dims((Length::ZERO, Length::px(height)))
}

/// `picture` with that at its corners.
pub fn floating<State: 'static, V: WidgetView<State>>(
    picture: V,
    of: Floating<'_, State>,
    theme: Theme,
) -> Box<AnyWidgetView<State>> {
    let time = time_on_chat(of.time, of.marks, of.shows_time, theme);
    let (beside, under) = match of.length {
        Some(_) => (-OVER, MARGIN),
        None => (BESIDE, 0.0),
    };
    let at_left = |left: f64, bottom: f64| Padding {
        left: Length::px(left.max(0.0)),
        bottom: Length::px(bottom),
        ..Padding::ZERO
    };
    let length = of.length.map(|length| {
        let length = length_on_chat(length, of.is_unheard, theme);
        let length = sized_box(length).padding(at_left(MARGIN, MARGIN));
        length.alignment(UnitPoint::BOTTOM_LEFT)
    });
    let space = of.widest - of.size.width - BESIDE;
    let panel = panel(of.forwarded, of.reply, space, theme);
    if of.outgoing {
        let time = sized_box(time).padding(at_left(0.0, under));
        let time = time.alignment(UnitPoint::BOTTOM_RIGHT);
        let panel = panel.map(|panel| {
            sized_box(panel).padding(Padding {
                right: Length::px(BESIDE),
                ..Padding::ZERO
            })
        });
        flex_row((panel, zstack((picture, length, time))))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::ZERO)
            .width(Dim::MaxContent)
            .boxed()
    } else {
        let time = sized_box(time).padding(at_left(of.size.width + beside, under));
        // The time is under it, if there isn't more room beside the picture
        let panel = panel.map(|panel| {
            let room = pill_height(&theme) + MARGIN;
            let panel = sized_box(panel).padding(at_left(BESIDE, room));
            zstack((panel, strut(of.size.height))).alignment(UnitPoint::TOP_LEFT)
        });
        let beside_it = flex_row((picture, panel))
            .cross_axis_alignment(CrossAxisAlignment::End)
            .gap(Length::ZERO)
            .width(Dim::MaxContent);
        zstack((beside_it, length, time.alignment(UnitPoint::BOTTOM_LEFT)))
            .alignment(UnitPoint::BOTTOM_LEFT)
            .boxed()
    }
}

/// Who a message is `forwarded` from and what it is a `reply` to, on the chat's background; at
/// most `widest` wide.
fn panel<State: 'static>(
    forwarded: Option<(&str, Face)>,
    reply: Option<Item<State>>,
    widest: f64,
    theme: Theme,
) -> Option<impl WidgetView<State> + use<State>> {
    let palette = theme.palette;
    let forwarded = forwarded.map(|(from, face)| {
        let from = line(from, face, palette.service_color);
        Item::new(Place::Start, from).around(LINE)
    });
    let parts: Vec<_> = forwarded.into_iter().chain(reply).collect();
    let shape = Shape {
        max_width: widest.max(0.0),
        corners: [RADIUS; 4],
        background: palette.date_pill,
        border: (0.0, Color::TRANSPARENT),
        tip: None,
    };
    (!parts.is_empty()).then(|| bubble(shape, column(0.0, parts)))
}

/// One to three `emoji` as a picture, and how large it is. That of the user's `own` message has
/// room for the time under small ones.
pub fn large_emoji<State: 'static>(
    emoji: &[String],
    own: bool,
    theme: Theme,
) -> (impl WidgetView<State> + use<State>, Size) {
    let small = theme.spacing.large_emoji + EMOJI_GAP;
    let (size, side) = if emoji.len() == 1 {
        (theme.spacing.lone_emoji, theme.spacing.lone_emoji)
    } else {
        (theme.spacing.large_emoji, small)
    };
    let time = pill_height(&theme);
    let height = if own {
        side.max(small + MARGIN + time)
    } else {
        side
    };
    let above = ((height - time).max(side) - side) / 2.0;
    let each = emoji.iter().map(|emoji| {
        let face = Face::new(None, (size * EMOJI) as f32, false);
        let letter = emoji_letter(
            emoji,
            face.in_lines(side as f32),
            theme.palette.text_primary,
            theme.over_stickers(),
        );
        let space = zstack((letter,)).alignment(UnitPoint::CENTER);
        space.dims((Length::px(side), Length::px(side)))
    });
    let each: Vec<_> = each.collect();
    let count = each.len() as f64;
    let width = count * (side + EMOJI_GAP) - EMOJI_GAP;
    let shown = flex_row(each)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(EMOJI_GAP))
        .padding(Padding {
            top: Length::px(above),
            ..Padding::ZERO
        })
        .dims((Length::px(width), Length::px(height)));
    (shown, Size::new(width, height))
}
