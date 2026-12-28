//! The open chat: header or selection bar, pinned strip, the virtualized timeline, the
//! quick bar, the inline bot panel and the composer, drawn from the session's
//! [`ChatVm`], [`RowVm`]s and [`ComposerVm`](tgrs_app::session::view_model::composer::ComposerVm).

use tgrs_app::{
    bridge::BackendCommand,
    session::{
        Action, Input, Menu, MessageOp, Open,
        view_model::{
            chat::{ChatVm, RowVm, SponsoredVm, no_chat},
            message::MessageVm,
        },
    },
    theme::{
        self,
        panels::{Panel, Side},
    },
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        badge::badge,
        button::{chip, svg_accent_button, svg_icon_button, text_button},
        date_pill::date_pill,
        divider::h_divider,
        label::{heading_label, label, muted_label, panel_subtitle, panel_title},
        message_text::{MessageText, StyledRun, TextEvent},
        picture::{self, Fit},
        text_box::text_box,
    },
    classes::ClassExt,
    focus::focus_on,
    molecules::{
        action_row::action_row,
        message_card::{LinkCardProps, MessageCardProps, message_card},
    },
    pointer_area::AreaEvent,
    tokens::{Theme, sides},
};
use xilem::{
    InsertNewline, WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{
            Dimensions, Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{
        FlexExt, ScrollDirection, flex_col, flex_row, portal, sized_box, virtual_scroll, zstack,
    },
};

use super::{Any, across};
use crate::state::AppState;

/// Telegram Desktop's `st::msgMaxWidth`.
const MSG_MAX_WIDTH: f64 = 430.0;

fn act(action: Action) -> impl Fn(&mut AppState) + Send + Sync + 'static {
    move |s: &mut AppState| s.dispatch(action.clone())
}

pub fn chat_pane_view(state: &mut AppState, theme: Theme) -> Any {
    let Some(vm) = state.session.chat_vm(state.at_bottom) else {
        let hint = flex_col((
            date_pill(no_chat().to_owned(), theme),
            muted_label(t!("gui-config-hint").to_owned(), theme),
        ))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(theme.spacing.sm))
        .dims(Dimensions::new(Dim::Stretch, Dim::Stretch));
        return zstack((background(state), hint)).boxed();
    };
    let ChatVm {
        header: h,
        selection,
        pinned,
        corner,
        is_group,
    } = vm;
    let chat_id = h.chat_id;

    let header: Any = if let Some(sel) = selection {
        flex_row((
            text_button(sel.forward, true, theme, act(Action::ForwardSelected)),
            text_button(sel.copy, false, theme, act(Action::CopySelected)),
            text_button(sel.delete, false, theme, act(Action::DeleteSelected(true))),
            sized_box(label("")).flex(1.0),
            text_button(
                sel.cancel.to_owned(),
                false,
                theme,
                act(Action::ClearSelection),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(6.0))
        .padding(sides([16.0, 0.0]))
        .boxed()
    } else {
        flex_row((
            flex_col((
                panel_title(h.title, theme),
                (!h.subtitle.is_empty())
                    .then(|| panel_subtitle(h.subtitle, h.subtitle_active, theme)),
            ))
            .main_axis_alignment(MainAxisAlignment::Center)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::px(1.0))
            .flex(1.0),
            h.is_forum.then(|| {
                svg_icon_button(
                    Icon::Topics.svg(),
                    h.topics_open,
                    theme,
                    act(Action::ToggleForumTopics(chat_id)),
                )
            }),
            svg_icon_button(
                Icon::Search.svg(),
                h.search_open,
                theme,
                act(Action::Open(Open::SearchMessages)),
            ),
            svg_icon_button(
                Icon::Pin.svg(),
                h.pins_open,
                theme,
                act(Action::Open(Open::PinnedMessages)),
            ),
            svg_icon_button(
                Icon::Info.svg(),
                h.profile_open,
                theme,
                act(Action::Open(Open::Profile(chat_id))),
            ),
            svg_icon_button(
                Icon::More.svg(),
                false,
                theme,
                act(Action::OpenMenu(Menu::Chat { chat_id })),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0))
        .padding(sides([16.0, 0.0]))
        .boxed()
    };

    let pinned_strip = pinned.map(|p| {
        flex_row((
            sized_box(label(""))
                .width(Length::px(3.0))
                .height(Length::px(28.0))
                .background_color(theme.palette.accent_text)
                .corner_radius(Length::px(2.0)),
            action_row(
                None,
                p.label,
                Some(p.snippet),
                theme,
                act(Action::CyclePinned),
            )
            .flex(1.0),
            svg_icon_button(
                Icon::Pin.svg(),
                false,
                theme,
                act(Action::Open(Open::PinnedMessages)),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(8.0))
        .padding(sides([14.0, 0.0]))
        .boxed()
    });

    let row_count = state.session.timeline.rows.len();
    let jump_to = state.timeline_jump_to.take().filter(|&idx| idx < row_count);
    let menu_target = match state.session.menu {
        Some(Menu::Message { message_id, .. }) => Some(message_id),
        _ => None,
    };
    // Index 0 is the newest row, at the bottom; the session counts from the oldest.
    let timeline = virtual_scroll(row_count, move |s: &mut AppState, idx: usize| {
        let row = row_count
            .checked_sub(idx + 1)
            .and_then(|r| s.session.row_vm(r, is_group));
        match row {
            None => sized_box(label("")).height(Length::px(24.0)).boxed(),
            Some(RowVm::Day(day)) => sized_box(date_pill(day, theme))
                .padding(Padding::from_vh(Length::px(8.0), Length::px(0.0)))
                .width(Dim::Stretch)
                .boxed(),
            Some(RowVm::Unread(text)) => sized_box(
                label(text)
                    .text_size(theme.typography.small)
                    .color(theme.palette.accent_text),
            )
            .padding(Padding::from_vh(Length::px(5.0), Length::px(16.0)))
            .background_color(theme.palette.surface)
            .width(Dim::Stretch)
            .boxed(),
            Some(RowVm::Message(m)) => message_view(s, chat_id, &m, menu_target, theme).boxed(),
            Some(RowVm::Sponsored(sp)) => sponsored_view(&sp, theme).boxed(),
        }
    })
    .direction(ScrollDirection::BottomToTop)
    .jump_to(jump_to)
    .on_scroll(move |s: &mut AppState, range: std::ops::Range<usize>| {
        s.at_bottom = range.start == 0;
        // Counted from the bottom here, from the top in the session
        for row in [range.end, range.start + 1] {
            if let Some(action) = s.session.row_shown(row_count.saturating_sub(row)) {
                s.dispatch(action);
            }
        }
        xilem::core::MessageResult::Nop
    });

    let mention_btn = (corner.mentions > 0).then(|| {
        chip(
            format!("@ {}", corner.mentions),
            true,
            theme,
            act(Action::JumpNextMention),
        )
    });
    let down_btn = corner.down.then(|| {
        let text = if corner.can_return {
            t!("gui-back").to_owned()
        } else if corner.unread > 0 {
            format!("↓ {}", corner.unread)
        } else {
            "↓".to_owned()
        };
        chip(
            text,
            corner.can_return || corner.unread > 0,
            theme,
            act(Action::ScrollDownOrReturn(false)),
        )
    });
    // Each by itself: a column of them would lie over the messages, and take their clicks
    let above = |bottom: f64| Padding {
        right: Length::px(12.0),
        bottom: Length::px(bottom),
        ..Padding::ZERO
    };
    let mention_btn = mention_btn
        .map(|button| sized_box(button).padding(above(if corner.down { 48.0 } else { 12.0 })));
    let down_btn = down_btn.map(|button| sized_box(button).padding(above(12.0)));

    let (mut header, mut pinned) = (Some(header), pinned_strip);
    let places = state.settings.theme.panels.clone();
    let mut bars = |state: &mut AppState, side| -> Vec<Any> {
        let panels = state.session.panels_at(&places, side).into_iter();
        let drawn = panels.filter_map(|panel| {
            let size = places.get(panel).size;
            // The composer grows with its text
            let (view, high) = match panel {
                Panel::Header => (header.take()?, Some(size)),
                Panel::Pinned => (pinned.take()?, Some(size)),
                Panel::Composer => (composer_view(state, size, theme).boxed(), None),
                _ => return None,
            };
            Some(across(view, high, side, theme).boxed())
        });
        drawn.collect()
    };
    let over = bars(state, Side::Top);
    let mut under = bars(state, Side::Bottom);
    under.reverse();
    let messages = zstack((background(state), timeline, mention_btn, down_btn))
        .alignment(UnitPoint::BOTTOM_RIGHT);

    flex_col((over, messages.flex(1.0), under))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .boxed()
}

/// The theme's picture behind the messages, once it is decoded.
fn background(state: &AppState) -> Option<impl WidgetView<AppState> + use<>> {
    let background = &state.settings.theme.background;
    let fit = match background.fit {
        theme::Fit::Cover => Fit::Cover,
        theme::Fit::Contain => Fit::Contain,
        theme::Fit::Stretch => Fit::Stretch,
        theme::Fit::Tile => Fit::Tile,
        theme::Fit::Center => Fit::Center,
    };
    let picture = state.background.clone()?;
    Some(picture::background(picture, fit, background.opacity))
}

fn message_view(
    s: &mut AppState,
    chat_id: i64,
    m: &MessageVm,
    menu_target: Option<i64>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let mid = m.id;
    let preview_image = m.media.as_ref().and_then(|md| match &md.image {
        Some(path) => s.image(path),
        None => md
            .minithumbnail
            .as_deref()
            .and_then(|b64| s.minithumbnail(mid, b64)),
    });
    let link = m
        .link_card
        .as_ref()
        .map(|c| c.url.clone())
        .or_else(|| m.bare_link.as_ref().map(|(url, _)| url.clone()));
    let link_card = m.link_card.as_ref().map(|card| LinkCardProps {
        site_name: card.site_name.clone(),
        title: card.title.clone(),
        description: card.description.clone(),
        thumbnail: card.thumbnail.as_ref().and_then(|path| s.image(path)),
        large: card.large,
    });
    let reply_target = m.reply.as_ref().and_then(|r| r.target);
    let multi = !s.session.timeline.selected.is_empty();
    let props = MessageCardProps {
        sender_id: m.sender_seed,
        sender: m.sender.clone(),
        initials: m.initials.clone(),
        is_grouped: m.grouped,
        is_last_in_group: m.show_avatar,
        is_group_chat: m.avatar_column,
        reply_preview: m.reply.as_ref().map(|r| (r.sender.clone(), r.text.clone())),
        forward_origin: m.forwarded.clone(),
        text: body_text(m),
        media_label: m.media.as_ref().and_then(|md| md.file_label.clone()),
        preview_image,
        preview_size: m.media.as_ref().map_or((240.0, 180.0), |md| {
            (f64::from(md.size.0), f64::from(md.size.1))
        }),
        is_sticker: m.media.as_ref().is_some_and(|md| md.is_sticker),
        meta: m.meta.clone(),
        reactions: m
            .reactions
            .iter()
            .map(|r| (r.emoji.clone(), r.label.clone(), r.chosen))
            .collect(),
        is_outgoing: m.outgoing,
        is_selected: m.selected || m.highlighted || menu_target == Some(mid),
        is_multi_select: multi,
        open_label: m
            .media
            .as_ref()
            .is_some_and(|md| md.opens_externally)
            .then(|| t!("gui-open").to_owned()),
        link_card,
        first_link: m.bare_link.as_ref().map(|(_, label)| label.clone()),
        max_bubble_width: MSG_MAX_WIDTH,
    };
    message_card(
        props,
        theme,
        move |st: &mut AppState| {
            if st.session.timeline.selected.is_empty() {
                st.dispatch(Action::OpenMenu(Menu::Message {
                    chat_id,
                    message_id: mid,
                }));
            } else {
                st.dispatch(Action::ToggleSelect(mid));
            }
        },
        move |st: &mut AppState| st.dispatch(Action::Message(MessageOp::OpenMedia, mid)),
        move |st: &mut AppState| {
            if let Some(url) = link.clone() {
                st.dispatch(Action::Command(BackendCommand::OpenUrl(url)));
            }
        },
        move |st: &mut AppState, emoji: String| {
            st.dispatch(Action::Message(MessageOp::React(emoji), mid));
        },
        move |st: &mut AppState| {
            if let Some(message_id) = reply_target {
                st.dispatch(Action::JumpTo {
                    message_id,
                    from: Some(mid),
                });
            }
        },
        move |st: &mut AppState, event| {
            st.dispatch(match event {
                TextEvent::Press { at, clicks } => Action::TextPress {
                    message_id: mid,
                    at,
                    clicks,
                },
                TextEvent::Drag { at } => Action::TextDrag { at },
                TextEvent::Release => Action::TextRelease,
            });
        },
        move |st: &mut AppState, event| {
            st.dispatch(match event {
                AreaEvent::Press { clicks, ctrl } => Action::MessagePress {
                    message_id: mid,
                    clicks,
                    toggle: ctrl,
                },
                AreaEvent::Drag => Action::MessageDrag(mid),
                AreaEvent::Release => Action::MessageRelease,
                AreaEvent::Menu => Action::OpenMenu(Menu::Message {
                    chat_id,
                    message_id: mid,
                }),
            });
        },
    )
}

/// The message's text for its bubble.
fn body_text(m: &MessageVm) -> MessageText {
    let runs = m.text.runs.iter().map(|run| {
        let style = run.style;
        StyledRun {
            range: run.range.clone(),
            bold: style.bold,
            italic: style.italic,
            underline: style.underline,
            strikethrough: style.strikethrough,
            dim: style.dim,
            code: style.code,
            link: style.link,
            mention: style.mention,
            hidden: style.spoiler && !m.spoiler_revealed,
        }
    });
    MessageText {
        text: m.text.text.as_str().into(),
        runs: runs.collect(),
        selection: m.text_selection.clone(),
    }
}

/// The composer, at least `size` high.
fn composer_view(
    state: &mut AppState,
    size: f32,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let vm = state.session.composer_vm();

    let banner = vm.banner.map(|b| {
        flex_row((
            muted_label(b.text, theme).flex(1.0),
            svg_icon_button(
                Icon::Close.svg(),
                false,
                theme,
                act(Action::CancelReplyEdit),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .padding(Padding::from_vh(Length::px(4.0), Length::px(12.0)))
    });

    let inline_panel = vm.inline.map(|p| {
        let header = flex_row((
            badge(
                p.badge.to_owned(),
                (theme.palette.surface_elevated, theme.palette.accent_text),
                theme,
            ),
            label(p.title)
                .text_size(theme.typography.small)
                .color(theme.palette.text_primary)
                .flex(1.0),
            p.notice.map(|n| muted_label(n.to_owned(), theme)),
            svg_icon_button(
                Icon::Close.svg(),
                false,
                theme,
                act(Action::CloseInlineResults),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(8.0))
        .padding(Padding::from_vh(Length::px(6.0), Length::px(12.0)));
        let error_row = p.error.map(|err| {
            sized_box(
                label(err)
                    .text_size(theme.typography.small)
                    .color(theme.palette.danger),
            )
            .padding(Padding::from_vh(Length::px(4.0), Length::px(12.0)))
        });
        let rows: Vec<_> = p
            .results
            .into_iter()
            .map(|r| {
                let secondary = (!r.description.is_empty()).then_some(r.description);
                action_row(
                    None,
                    format!("[{}] {}", r.label, r.title),
                    secondary,
                    theme,
                    act(Action::SendInlineResult(r.index)),
                )
            })
            .collect();
        let body = sized_box(
            portal(
                flex_col((
                    error_row,
                    flex_col(rows)
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .gap(Length::px(2.0)),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .padding(Padding::from_vh(Length::px(4.0), Length::px(8.0))),
            )
            .constrain_horizontal(true),
        )
        .height(Length::px(180.0));
        flex_col((h_divider(theme), header, h_divider(theme), body))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(0.0))
            .background_color(theme.palette.surface)
    });

    let text = state.session.composer.text.clone();
    let focus = state.focus_request(Input::Composer);
    let row = flex_row((
        svg_icon_button(Icon::Attach.svg(), false, theme, act(Action::PickFiles)),
        svg_icon_button(
            Icon::Paste.svg(),
            false,
            theme,
            act(Action::PasteAttachment),
        ),
        focus_on(
            focus,
            text_box(text, vm.placeholder, theme, |s: &mut AppState, val| {
                s.dispatch(Action::SetComposerText(val));
            })
            .insert_newline(InsertNewline::OnShiftEnter)
            .on_enter(|s: &mut AppState, _| s.dispatch(Action::SendComposer))
            .with_class("composer")
            // Only as high as its text, to be in the middle
            .height(Dim::MaxContent),
            |s: &mut AppState, focused| s.composer_focused = focused,
        )
        .flex(1.0),
        svg_icon_button(
            Icon::Emoji.svg(),
            vm.picker.is_some(),
            theme,
            act(Action::TogglePicker),
        ),
        svg_icon_button(
            (if vm.silent { Icon::BellOff } else { Icon::Bell }).svg(),
            vm.silent,
            theme,
            act(Action::ToggleSilent),
        ),
        svg_accent_button(Icon::Send.svg(), theme, act(Action::SendComposer)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(4.0))
    .padding(sides([10.0, 0.0]));
    // As high as the panel, or as its text
    let least = sized_box(label(""))
        .width(Length::ZERO)
        .height(Length::px(f64::from(size)));
    let row = flex_row((least, row.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::ZERO);
    flex_col((inline_panel, banner, row))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
}

fn sponsored_view(s: &SponsoredVm, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let chat_id = s.chat_id;
    let message_id = s.message_id;
    let card = flex_col((
        flex_row((
            label(s.badge)
                .text_size(theme.typography.small)
                .color(theme.palette.accent_text),
            text_button(
                s.about_label.to_owned(),
                false,
                theme,
                move |app: &mut AppState| {
                    app.dispatch(Action::OpenSponsoredInfo {
                        chat_id,
                        message_id,
                    });
                },
            ),
        ))
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .width(Dim::Stretch),
        (!s.title.is_empty()).then(|| heading_label(s.title.clone(), theme)),
        (!s.body.is_empty()).then(|| muted_label(s.body.clone(), theme)),
        s.has_action.then(|| {
            text_button(
                s.button_text.clone(),
                true,
                theme,
                move |app: &mut AppState| {
                    app.dispatch(Action::ClickSponsoredMessage {
                        chat_id,
                        message_id,
                    });
                },
            )
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(6.0))
    .padding(Length::px(12.0))
    .background_color(theme.palette.surface)
    .corner_radius(Length::px(10.0));

    sized_box(card)
        .padding(Padding::from_vh(Length::px(6.0), Length::px(16.0)))
        .width(Dim::Stretch)
}
