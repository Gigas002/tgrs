//! One message of the timeline: its bubble and what is in it.

use std::ops::Range;

use gpui::{
    AnyElement, Context, Div, ElementId, Focusable, ImageSource, MouseButton, MouseDownEvent,
    MouseMoveEvent, ObjectFit, Pixels, Rgba, Stateful, Window, div, img, prelude::*, px,
};
use tgrs_app::{
    bridge::BackendCommand,
    player::Spot,
    session::{
        Action, Menu, MessageOp,
        view_model::message::{
            AlbumTileVm, BlockquoteVm, CodeBlockVm, LinkCardVm, MediaVm, MessageVm, ReplyVm, album,
            picture::Place,
        },
    },
    theme::chat::{Links, Quotes, Reactions, Spoilers, TailShape, Time},
};
use tgrs_assets::Icon;
use tgrs_core::{model::TextStyle, syntax::SyntaxTokenKind};
use tgrs_gpui_ui::{
    atoms::{
        avatar::{Avatar, Face as Picture, avatar},
        button::{ButtonKind, icon, text_button},
        label::line,
        message_time::{message_time, time_at_end},
        picture::{cover, selected_over},
        reaction::{Reaction, reaction, reaction_chip},
        reveal::reveals,
        selectable_text::{End, MessageText, SelectableText, StyledRun},
    },
    molecules::{
        beside::share_button,
        bubble::{Behind, Bubble, Tail, bubble, quote},
        selection::check,
    },
    tokens::{Face, Lettered, NightPalette as P, Size, Typeface},
};

#[cfg(feature = "bot-keyboards")]
use super::super::bot_buttons;
use super::super::{keeps_press, marks, on_part_click};
use crate::app::TelegramApp;

mod corners;
mod files;
mod pictures;

pub(crate) use corners::Reacting;

/// Corners of what is in a bubble.
const CORNER: Pixels = px(6.0);
/// The most height the picture of a large preview gets.
const LARGE_THUMBNAIL: Pixels = px(190.0);
/// The size of that of a small one.
const SMALL_THUMBNAIL: Pixels = px(54.0);

/// The color of the bar beside something quoted in the message.
fn reply_bar(outgoing: bool) -> Rgba {
    if outgoing {
        P::reply_bar_out()
    } else {
        P::reply_bar_in()
    }
}

/// The color of who the message is forwarded from, and the like.
fn service_color(outgoing: bool) -> Rgba {
    if outgoing {
        P::from_out()
    } else {
        P::from_in()
    }
}

fn syntax_color(kind: SyntaxTokenKind) -> Rgba {
    match kind {
        SyntaxTokenKind::Keyword => gpui::rgb(0xc792ea),
        SyntaxTokenKind::String => gpui::rgb(0xc3e88d),
        SyntaxTokenKind::Comment => P::text_secondary(),
        SyntaxTokenKind::Number => gpui::rgb(0xf78c6c),
        SyntaxTokenKind::Type => gpui::rgb(0xffcb6b),
        SyntaxTokenKind::Macro => gpui::rgb(0x82aaff),
        SyntaxTokenKind::DiffAdd => gpui::rgb(0x81c784),
        SyntaxTokenKind::DiffDel => P::danger(),
        SyntaxTokenKind::Punctuation | SyntaxTokenKind::Plain => P::text_primary(),
    }
}

/// A [`TextStyle`] as the selectable text's run.
fn styled_run(range: Range<usize>, s: TextStyle) -> StyledRun {
    StyledRun {
        range,
        bold: s.bold,
        italic: s.italic,
        underline: s.underline,
        strikethrough: s.strikethrough,
        dim: s.dim,
        code: s.code,
        link: s.link,
        mention: s.mention,
        spoiler: s.spoiler,
    }
}

/// `words` in as many lines as they need.
fn paragraph(words: impl Into<gpui::SharedString>, face: impl Into<Face>, color: Rgba) -> Div {
    let words = div().min_w_0().child(words.into());
    words.face(face.into()).text_color(color)
}

/// The ID of the `part` of a message.
fn part(part: &'static str, message_id: i64) -> ElementId {
    (part, message_id as u64).into()
}

/// The time and what happened to the message, at the bubble's right.
fn meta(m: &MessageVm) -> Div {
    let color = if m.bare {
        P::text_primary()
    } else if m.outgoing {
        P::meta_out()
    } else {
        P::meta_in()
    };
    let marked = if m.bare { color } else { P::message_sent() };
    let line = message_time(m.time.clone(), marks(m.read), color, marked);
    let place = div().flex().self_end();
    if m.bare {
        let place = place.px(px(7.0)).py(px(1.0)).rounded(px(10.0));
        place.bg(P::date_pill()).child(line)
    } else {
        place.child(line)
    }
}

impl TelegramApp {
    pub(super) fn render_message_row(
        &mut self,
        chat_id: i64,
        m: &MessageVm,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mid = m.id;
        let above = if m.grouped {
            Size::group_gap()
        } else {
            Size::message_gap()
        };
        let column = if m.avatar_column {
            Size::message_avatar() + Size::message_avatar_gap()
        } else {
            px(0.0)
        };
        let [near, far] = [Size::message_margin(), Size::message_far_margin()];
        let selection = self.settings.theme.chat.selection;
        let picked = self.sliding.check(m, selection);
        let marks = self.sliding.marks();
        // The user's own messages make room for the marks
        let aside = picked.filter(|_| m.outgoing);
        let aside = aside.map_or(px(0.0), |_| {
            (Size::check_room() - near).max(px(0.0)) * marks
        });
        let max_width = px(width) - near - far - column;
        let chat = &self.settings.theme.chat;
        let tail = chat.bubble_tails.then_some(match chat.tail_shape {
            TailShape::Corner => Tail::Corner,
            TailShape::Curve => Tail::Curve,
        });
        let floats = self.floats(m);
        let widest = if floats {
            max_width
        } else {
            Size::bubble_width()
        };
        let mut look = Bubble {
            outgoing: m.outgoing,
            bare: m.bare,
            covered: floats,
            grouped: m.grouped,
            last_in_group: m.last_in_group,
            over_buttons: m.buttons_below,
            tail,
            max_width: max_width.min(widest).max(px(80.0)),
        };
        let pictures = self.picture_place(m, &look, window, cx);
        if let Some(place) = pictures {
            look.max_width = px(place.size.0);
            look.covered = !m.has_more_over_media() && !self.has_more_under_media(m);
        }
        let picture = m.avatar_column.then(|| {
            let face = m.show_avatar.then(|| Avatar {
                face: Picture::of(m.sender_avatar.clone(), m.initials.clone()),
                colors: P::picture(m.sender_seed),
                dot: None,
            });
            let shown = face.map(|face| avatar(face, Size::message_avatar().into()));
            div().w(column).flex_shrink_0().children(shown)
        });
        let bubble = P::in_message(m.has_selected_colors(selection), || {
            bubble(look, self.message_parts(m, &look, pictures, window, cx))
        });
        let bubble = if m.time_waits {
            reveals(bubble)
        } else {
            bubble
        };
        let bubble = self.with_corners(bubble, m, window, cx);
        #[cfg(feature = "bot-keyboards")]
        let (bubble, under) = if m.buttons_below {
            bot_buttons::under_message(bubble, m, &look, cx)
        } else {
            (bubble, px(0.0))
        };
        #[cfg(not(feature = "bot-keyboards"))]
        let under = px(0.0);
        let check = picked.map(|picked| {
            let icon = picked.then(|| Icon::Picked.path());
            check(icon, Size::message_gap_below() + under, marks)
        });
        let share = m.shares.then(|| {
            let path = Icon::ForwardFilled.path();
            share_button(part("share", mid), path, under, |button| {
                on_part_click(button, Action::Message(MessageOp::Forward, mid), cx)
            })
        });
        div()
            .relative()
            .w_full()
            .pl(if m.outgoing { far - aside } else { near })
            .pr(if m.outgoing { near + aside } else { far })
            .pt(above)
            .pb(Size::message_gap_below())
            .when(m.has_colored_row(selection), |row| {
                row.bg(P::selection_overlay())
            })
            .flex()
            .items_end()
            .when(m.outgoing, Styled::justify_end)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    let menu = Menu::Message {
                        chat_id,
                        message_id: mid,
                    };
                    this.open_menu(menu, ev.position, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    let press = Action::MessagePress {
                        message_id: mid,
                        clicks: ev.click_count,
                        toggle: ev.modifiers.control,
                    };
                    this.dispatch(press, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                let from = this.session.timeline.pressed;
                if ev.pressed_button == Some(MouseButton::Left) && from.is_some_and(|id| id != mid)
                {
                    this.dispatch(Action::MessageDrag(mid), cx);
                }
            }))
            .children(picture)
            .child(bubble)
            .children(share)
            .children(check)
    }

    /// The link of `m` that is there once more under its text.
    fn link_row<'a>(&self, m: &'a MessageVm) -> Option<&'a (String, String)> {
        let shown = self.settings.theme.chat.link_row;
        m.bare_link.as_ref().filter(|_| shown)
    }

    fn has_more_under_media(&self, m: &MessageVm) -> bool {
        m.has_more_under_media() || self.link_row(m).is_some()
    }

    /// What is in the bubble with this `look`; the place of `pictures` that go to its edges.
    fn message_parts(
        &mut self,
        m: &MessageVm,
        look: &Bubble,
        pictures: Option<Place>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let inline = self.settings.theme.chat.time == Time::Inline && !m.bare;
        let mut end = inline.then(|| time_at_end(m.time.clone(), marks(m.read)));
        let link_row = self.link_row(m).cloned();
        let buttons = m.has_buttons_inside();
        let floats = self.floats(m);
        let mut parts = Vec::new();
        if m.show_sender {
            let face = Typeface::sender();
            let face = Face {
                line_height: Some(face.size * f32::from(Size::name_line())),
                ..face
            };
            let name = line(m.sender.clone(), face, P::peer(m.sender_seed));
            parts.push(name.into_any_element());
        }
        if floats {
            let shown = self.floating(m, look.max_width, window, cx);
            parts.push(shown.into_any_element());
        } else if let Some(from) = &m.forwarded {
            let face = Face::from(Size::quote_text()).bold();
            let from = line(from.clone(), face, service_color(m.outgoing));
            parts.push(from.into_any_element());
        }
        if let Some(reply) = m.reply.as_ref().filter(|_| !floats) {
            parts.push(self.reply_quote(m, reply, cx));
        }
        let others = [!parts.is_empty(), self.has_more_under_media(m)];
        parts.extend(self.files(m, look, others, &mut end, window, cx));
        if let Some(place) = pictures {
            let last = !self.has_more_under_media(m);
            let edges = [parts.is_empty(), last];
            parts.push(self.pictures(m, look, place, edges, cx).into_any_element());
            if last {
                // The time is on them
                return parts;
            }
        } else if !m.album.is_empty() {
            parts.push(self.album(&m.album, look.content_width(), cx));
        } else if let Some(media) = m
            .media
            .as_ref()
            .filter(|media| !floats && media.file.is_none())
        {
            self.media(m.id, media, &mut parts, cx);
        }
        if !m.bare {
            let is_last =
                m.link_card.is_none() && link_row.is_none() && m.reactions.is_empty() && !buttons;
            self.words(m, look, is_last, &mut end, &mut parts, cx);
        }
        if let Some(card) = &m.link_card {
            parts.push(self.link_card(m, card, look.content_width(), cx));
        }
        if let Some((url, label)) = link_row {
            let link = div()
                .id(part("msg-link", m.id))
                .flex()
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .child(icon(Icon::Link.path(), 13.0, P::accent_text()))
                .child(line(label, Size::small(), P::accent_text()));
            parts.push(opens(link, url, cx).into_any_element());
        }
        if !m.reactions.is_empty() {
            let end = if buttons { None } else { end.take() };
            parts.push(self.reactions(m, end, cx).into_any_element());
        }
        #[cfg(feature = "bot-keyboards")]
        if buttons {
            parts.push(keyboard(m, cx).into_any_element());
        }
        if let Some(end) = end {
            parts.push(end.alone().into_any_element());
        } else if !inline && !floats {
            parts.push(meta(m).into_any_element());
        }
        parts
    }

    /// The text of `m` and what is quoted in it. If that `is_last` in its bubble, the text ends
    /// with `end`.
    fn words(
        &self,
        m: &MessageVm,
        look: &Bubble,
        is_last: bool,
        end: &mut Option<End>,
        parts: &mut Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) {
        if !m.text.text.is_empty() {
            let ends = is_last && m.code_blocks.is_empty() && m.blockquotes.is_empty();
            let end = if ends { end.take() } else { None };
            parts.push(self.message_text(m, look.content_width(), end, cx));
        }
        for block in &m.code_blocks {
            parts.push(code_block(m.id, block, cx).into_any_element());
        }
        for quoted in &m.blockquotes {
            parts.push(self.quote_card(m, quoted, cx));
        }
    }

    /// What `media` is seen as in a box of this `size`: all of it, or it `covers` the box.
    fn media_picture(
        &mut self,
        media: &MediaVm,
        size: (f32, f32),
        covers: bool,
    ) -> Option<ImageSource> {
        let still = self.small_picture(media);
        let moving = media.moving.as_deref();
        self.moving(still, moving, media.pixels, size, covers, Spot::Chat)
    }

    /// The small picture that is there before `media` is.
    fn small_picture(&mut self, media: &MediaVm) -> Option<ImageSource> {
        match (&media.image, &media.minithumbnail) {
            (Some(path), _) => Some(path.clone().into()),
            (None, Some(base64)) => self.preview(base64).map(Into::into),
            (None, None) => None,
        }
    }

    fn album(
        &mut self,
        tiles: &[AlbumTileVm],
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let places = self.album_places(tiles, width.into(), album::GAP);
        let (wide, high) = places.size;
        let mut shown = div().relative().w(px(wide)).h(px(high));
        for (tile, at) in tiles.iter().zip(places.tiles) {
            let message_id = tile.message_id;
            let (wide, high) = (px(at.width), px(at.height));
            let size = (at.width, at.height);
            let tile = match self.media_picture(&tile.media, size, true) {
                Some(picture) => {
                    let picture = cover(img(picture), wide, high, CORNER);
                    let button = pictures::stop_button(&tile.media);
                    picture
                        .children(selected_over([CORNER; 4]))
                        .children(button.map(|button| button.on([wide, high])))
                }
                None => div()
                    .w(wide)
                    .h(high)
                    .rounded(CORNER)
                    .bg(P::surface_elevated())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(line(
                        tile.media.kind.label(),
                        Size::small(),
                        P::text_secondary(),
                    )),
            };
            let tile = tile.id(part("album-tile", message_id)).cursor_pointer();
            let tile = shows_media(tile, message_id, cx);
            let place = div().absolute().left(px(at.left)).top(px(at.top));
            shown = shown.child(place.child(tile));
        }
        shown.into_any_element()
    }

    fn media(
        &mut self,
        message_id: i64,
        media: &MediaVm,
        parts: &mut Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) {
        if let Some(picture) = self.media_picture(media, media.size, false) {
            let (width, height) = media.size;
            let radius = if media.is_sticker {
                px(0.0)
            } else {
                Size::radius()
            };
            let picture = img(picture)
                .w(px(width))
                .h(px(height))
                .object_fit(ObjectFit::Contain)
                .rounded(radius);
            let over = (!media.is_sticker).then(|| selected_over([radius; 4]));
            let button = pictures::stop_button(media);
            let picture = div()
                .relative()
                .child(picture)
                .children(over.flatten())
                .children(button.map(|button| button.on([px(width), px(height)])));
            parts.push(if media.opens_externally {
                let shown = div().id(part("media-open", message_id)).cursor_pointer();
                shows_media(shown.child(picture), message_id, cx).into_any_element()
            } else {
                picture.into_any_element()
            });
        }
        if let Some(label) = &media.file_label {
            let open = Face::from(Size::small()).bold();
            let file = div()
                .id(part("open-media", message_id))
                .px(px(8.0))
                .py(px(5.0))
                .rounded(Size::radius())
                .bg(P::surface_elevated())
                .hover(|file| file.bg(P::surface_hover()))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(line(label.clone(), Size::small(), P::text_primary()))
                .child(line(media.press(), open, P::accent_text()).flex_shrink_0());
            parts.push(shows_media(file, message_id, cx).into_any_element());
        }
    }

    /// The text of `m`, `widest` wide at most.
    fn text_of(&self, m: &MessageVm, widest: Pixels) -> MessageText {
        use tgrs_gpui_ui::tokens::Control;

        let chat = &self.settings.theme.chat;
        let runs = m.text.runs.iter();
        MessageText {
            text: m.text.text.clone().into(),
            runs: runs
                .map(|run| styled_run(run.range.clone(), run.style))
                .collect(),
            spoilers: !m.has_spoiler || m.spoiler_revealed,
            color: Control::bubble(m.outgoing).style().foreground,
            outgoing: m.outgoing,
            plain_links: chat.links == Links::Plain,
            widest,
            fit: chat.fit_text,
            dust: chat.spoilers == Spoilers::Dust,
        }
    }

    /// The text of `m`, `widest` wide at most, and what it ends with.
    fn message_text(
        &self,
        m: &MessageVm,
        widest: Pixels,
        end: Option<End>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let message_id = m.id;
        let (down, moved, up) = (cx.entity(), cx.entity(), cx.entity());
        SelectableText::new(part("msg-text", message_id), self.text_of(m, widest))
            .ends_with(end)
            .selection(m.text_selection.clone())
            .dragging(m.text_dragging)
            .on_mouse_down(move |at, clicks, window, cx| {
                down.update(cx, |this, cx| {
                    let focus = this.focus_handle(cx);
                    window.focus(&focus, cx);
                    let press = Action::TextPress {
                        message_id,
                        at,
                        clicks,
                    };
                    this.dispatch(press, cx);
                });
            })
            .on_mouse_move(move |at, _, cx| {
                moved.update(cx, |this, cx| this.dispatch(Action::TextDrag { at }, cx));
            })
            .on_mouse_up(move |_, cx| {
                up.update(cx, |this, cx| this.dispatch(Action::TextRelease, cx));
            })
            .into_any_element()
    }

    /// The reactions to `m`, and what the last row of them ends with.
    fn reactions(&self, m: &MessageVm, end: Option<End>, cx: &Context<Self>) -> Div {
        let pills = self.settings.theme.chat.reactions == Reactions::Pills;
        let mut shown = Vec::new();
        for (at, vm) in m.reactions.iter().enumerate() {
            let id = ElementId::Name(format!("msg-react-{}-{at}", m.id).into());
            let glyph = vm.custom.then(|| Icon::Star.path());
            let pill = if pills {
                let vm = Reaction {
                    icon: glyph,
                    emoji: vm.emoji.clone().into(),
                    count: vm.count,
                    chosen: vm.chosen,
                    outgoing: m.outgoing,
                };
                reaction(id, &vm)
            } else {
                let words = if vm.custom {
                    vm.count.to_string()
                } else {
                    vm.label.clone()
                };
                reaction_chip(id, glyph, words, vm.chosen)
            };
            let react = Action::Message(MessageOp::React(vm.emoji.clone()), m.id);
            shown.push(on_part_click(pill, react, cx));
        }
        let end = end.map(|end| {
            let gap = end.gap - Size::reaction_gap();
            let room = div().flex_1().flex_shrink_0().self_end().pl(gap);
            room.flex().justify_end().child(end.alone())
        });
        div()
            .flex()
            .flex_wrap()
            .gap(Size::reaction_gap())
            .mt(Size::reaction_margin())
            .ml(-Size::reaction_inset())
            .children(shown)
            .children(end)
    }

    /// Something the message of `m` quotes, beside a bar of the color `bar`.
    fn quote(&self, id: ElementId, bar: Rgba, clickable: bool, content: Div) -> Stateful<Div> {
        let behind = match self.settings.theme.chat.quotes {
            Quotes::Plain => Behind::Plain,
            Quotes::Colored => Behind::Bar,
        };
        quote(id, clickable, bar, behind, content)
    }

    fn reply_quote(&self, m: &MessageVm, reply: &ReplyVm, cx: &Context<Self>) -> AnyElement {
        let floats = self.floats(m);
        let who = reply.sender_seed.map(P::peer);
        let colored = self.settings.theme.chat.quotes == Quotes::Colored;
        let (bar, sender) = match who {
            _ if floats => (P::service_color(), P::service_color()),
            // In a message of the user's own everything is a shade of its color
            _ if colored && m.outgoing => (reply_bar(true), service_color(true)),
            Some(who) if colored => (who, who),
            _ => (
                reply_bar(m.outgoing),
                who.unwrap_or_else(|| service_color(m.outgoing)),
            ),
        };
        let face = Face::from(Size::quote_text());
        let color = if floats { sender } else { P::quote_color() };
        let words = div()
            .flex()
            .flex_col()
            .gap(Size::quote_line_gap())
            .child(line(reply.sender.clone(), face.clone().bold(), sender))
            .child(line(reply.text.clone(), face, color));
        let id = part("reply-jump", m.id);
        let clickable = reply.target.is_some();
        let quoted = if floats {
            quote(id, clickable, bar, Behind::Panel, words)
        } else {
            self.quote(id, bar, clickable, words)
        };
        match reply.target {
            Some(message_id) => {
                let from = Some(m.id);
                let jump = Action::JumpTo { message_id, from };
                on_part_click(quoted, jump, cx).into_any_element()
            }
            None => quoted.into_any_element(),
        }
    }

    fn quote_card(&self, m: &MessageVm, vm: &BlockquoteVm, cx: &Context<Self>) -> AnyElement {
        let (message_id, index) = (m.id, vm.index);
        let face = Face::from(Size::quote_text());
        let toggle = vm.toggle_label;
        let toggle =
            toggle.map(|label| line(label, face.clone().bold(), service_color(m.outgoing)));
        let words = div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(paragraph(vm.text.clone(), face, P::quote_color()))
            .children(toggle);
        let id = ElementId::Name(format!("quote-toggle-{message_id}-{index}").into());
        let quoted = self.quote(id, reply_bar(m.outgoing), true, words);
        let toggle = Action::ToggleBlockquote { message_id, index };
        on_part_click(quoted, toggle, cx).into_any_element()
    }

    /// The preview of a link of `m` in a text `width` wide at most.
    fn link_card(
        &self,
        m: &MessageVm,
        card: &LinkCardVm,
        width: Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let face = Face::from(Size::quote_text());
        let words = [
            (
                &card.site_name,
                face.clone().bold(),
                service_color(m.outgoing),
            ),
            (&card.title, face.clone().bold(), P::text_primary()),
            (&card.description, face, P::quote_color()),
        ];
        let words = words.into_iter().filter(|(words, ..)| !words.is_empty());
        let words = words.map(|(words, face, color)| paragraph(words.clone(), face, color));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .children(words);
        let picture = card.thumbnail.clone().map(|path| {
            let [width, height] = if card.large {
                let beside = Size::quote_bar() + Size::quote_left() + Size::quote_right();
                let width = (width - beside).max(px(1.0));
                [width, LARGE_THUMBNAIL.min(width * 0.55)]
            } else {
                [SMALL_THUMBNAIL; 2]
            };
            let picture = cover(img(path), width, height, CORNER);
            picture.children(selected_over([CORNER; 4]))
        });
        let content = if card.large {
            let content = div().flex().flex_col().gap(px(4.0));
            content.child(words.flex_none()).children(picture)
        } else {
            let content = div().flex().items_start().gap(px(8.0));
            content.child(words).children(picture)
        };
        let id = part("link-preview", m.id);
        let quoted = self.quote(id, reply_bar(m.outgoing), true, content);
        opens(quoted, card.url.clone(), cx).into_any_element()
    }
}

/// `element`, which opens `url` when it is clicked.
fn opens(element: Stateful<Div>, url: String, cx: &Context<TelegramApp>) -> Stateful<Div> {
    on_part_click(element, Action::Command(BackendCommand::OpenUrl(url)), cx)
}

/// `element`, which opens what the message shows when it is clicked, or selects the message
/// while others are selected.
fn shows_media(
    element: Stateful<Div>,
    message_id: i64,
    cx: &Context<TelegramApp>,
) -> Stateful<Div> {
    on_part_click(element, Action::MediaPress(message_id), cx)
}

fn code_block(message_id: i64, block: &CodeBlockVm, cx: &Context<TelegramApp>) -> Div {
    let index = block.index;
    let id = ElementId::Name(format!("copy-code-{message_id}-{index}").into());
    let copy = text_button(id, block.copy_label, ButtonKind::Plain, cx);
    let copy = keeps_press(copy).on_click(cx.listener(move |this, _, _, cx| {
        this.dispatch(Action::CopyCodeBlock { message_id, index }, cx);
    }));
    let title = Face::from(Size::small()).bold();
    let header = div()
        .w_full()
        .px(px(8.0))
        .py(px(4.0))
        .bg(P::surface_elevated())
        .flex()
        .items_center()
        .justify_between()
        .child(line(block.header.clone(), title, P::accent_text()))
        .child(copy);
    let lines = tgrs_core::syntax::split_spans_by_line(&block.code, &block.tokens);
    let lines = lines.into_iter().map(|tokens| {
        let empty = tokens.is_empty().then_some(" ");
        let tokens = tokens
            .into_iter()
            .map(|(words, kind)| div().text_color(syntax_color(kind)).child(words.to_owned()));
        let line = div().flex().flex_wrap().face(Typeface::code());
        line.children(empty).children(tokens)
    });
    let lines = div()
        .w_full()
        .px(px(8.0))
        .py(px(6.0))
        .flex()
        .flex_col()
        .children(lines);
    div()
        .w_full()
        .mt(px(3.0))
        .rounded(CORNER)
        .bg(P::surface())
        .border_1()
        .border_color(P::border())
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(header)
        .child(lines)
}

/// The buttons a bot put under its message.
#[cfg(feature = "bot-keyboards")]
fn keyboard(m: &MessageVm, cx: &Context<TelegramApp>) -> Div {
    let message_id = m.id;
    let rows = m.inline_keyboard.iter().enumerate().map(|(row, buttons)| {
        let buttons = buttons.iter().enumerate().map(|(at, button)| {
            let id = ElementId::Name(format!("msg-ikb-{message_id}-{row}-{at}").into());
            let shown = div()
                .id(id)
                .flex_1()
                .px(px(8.0))
                .py(px(5.0))
                .rounded(CORNER)
                .bg(P::surface_elevated())
                .hover(|button| button.bg(P::surface_selected_hover()))
                .cursor_pointer()
                .child(line(button.text.clone(), Size::small(), P::accent_text()));
            let press = Action::PressInlineButton {
                message_id,
                action: button.action.clone(),
            };
            on_part_click(shown, press, cx)
        });
        div().flex().gap(px(4.0)).children(buttons)
    });
    div().flex().flex_col().gap(px(4.0)).children(rows)
}
