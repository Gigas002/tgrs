//! The open chat: header or selection bar, pinned strip, the virtualized timeline, the
//! quick bar, the inline bot panel and the composer, drawn from the session's
//! [`ChatVm`], [`RowVm`]s and [`ComposerVm`](tgrs_app::session::view_model::composer::ComposerVm).

use tgrs_app::{
    session::{
        Action, Input, Open,
        view_model::{
            chat::{
                ChatVm, CornerFace, PinnedStripVm, RowVm, SelectionBarVm, SelectionButtonVm,
                SelectionOp, SponsoredVm, no_chat, sliding::Sliding,
            },
            layout::ToastAt,
        },
    },
    theme::{
        self,
        chat::{CornerButtons, SelectionBar},
        panels::{Panel, Side},
    },
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        badge::badge,
        button::{svg_icon_button, text_button},
        date_pill::date_pill,
        divider::{h_divider, separator},
        frames::frames,
        label::{heading_label, label, muted_label},
        laid_out::{clipped, measured},
        picture::{self, Fit},
        scrolled::scrolled,
        text_box::text_box,
        unread_bar::unread_bar,
    },
    classes::ClassExt,
    focus::focus_on,
    molecules::{
        action_row::{ActionRow, action_row},
        corner_button::{self, CornerButton, corner_button},
        selection::{selection_button, selection_cancel},
        strip::{Bar, banner, pinned, strip_button},
    },
    pointer_area::{AreaEvent, pointer_area},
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
        FlexExt, ScrollDirection, ZStackExt, flex_col, flex_row, sized_box, transformed,
        virtual_scroll, zstack,
    },
};

use super::{Any, across, act, bar, buttons::buttons, status_toast, titles};
use crate::state::AppState;

#[cfg(feature = "bot-keyboards")]
mod bot_buttons;
mod hints;
mod message;

pub use message::corners::Reacting;
use message::{corners::at_corners, message_row};

pub fn chat_pane_view(state: &mut AppState, theme: Theme) -> Any {
    let vm = state.session.chat_vm(state.is_at_bottom());
    state.follow_chat(vm.as_ref());
    let Some(vm) = vm else {
        let hint = flex_col((
            date_pill(no_chat(), theme),
            muted_label(t!("gui-config-hint").to_owned(), theme),
        ))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(theme.spacing.sm))
        .dims(Dimensions::new(Dim::Stretch, Dim::Stretch));
        return zstack((
            background(state),
            super::decorations(
                state,
                theme::decorations::Target::Chat,
                theme::decorations::Layer::Behind,
            ),
            hint,
            super::decorations(
                state,
                theme::decorations::Target::Chat,
                theme::decorations::Layer::Above,
            ),
        ))
        .boxed();
    };
    let ChatVm {
        header: h,
        pinned,
        is_group,
        ..
    } = vm;
    let chat_id = h.chat_id;
    let sizes = theme.spacing;

    let selected = state.sliding.bar().map(|(bar, over)| {
        let look = state.settings.theme.chat.selection_bar;
        (selection_bar(bar, look, theme), over)
    });
    let header = |state: &AppState| {
        let (left, right) = buttons(state, Panel::Header, theme);
        let color = if h.subtitle_active {
            theme.palette.accent_text
        } else {
            theme.palette.text_secondary
        };
        let title = titles(&h.title, (&h.subtitle, color), sizes.header_line_gap, theme);
        let gap = if left.is_empty() { 0.0 } else { 8.0 };
        let title = sized_box(title).padding(Padding::left(Length::px(gap)));
        flex_row((left, title.flex(1.0), right))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(sizes.header_gap))
            .padding(Padding {
                left: Length::px(sizes.header_left),
                right: Length::px(sizes.header_right),
                ..Padding::ZERO
            })
            .boxed()
    };
    let header = match selected {
        Some((selected, over)) if over > 0.0 => {
            let high = state.settings.theme.panels.get(Panel::Header).size;
            making_way(selected, header(state), f64::from(high), f64::from(over))
        }
        Some((selected, _)) => selected,
        None => header(state),
    };

    let pinned_strip = pinned.map(|pinned| pinned_strip(&pinned, theme).boxed());

    let row_count = state.session.timeline.rows.len();
    let jump_to = state.timeline_jump_to.take().filter(|&idx| idx < row_count);
    // Index 0 is the newest row, at the bottom; the session counts from the oldest.
    let timeline = virtual_scroll(row_count, move |s: &mut AppState, idx: usize| {
        let row = row_count
            .checked_sub(idx + 1)
            .and_then(|r| s.session.row_vm(r, is_group));
        let shown = match row {
            None => sized_box(label("")).height(Length::px(24.0)).boxed(),
            Some(RowVm::Day(day)) => {
                let room = [sizes.service_margin_top, sizes.service_margin_bottom];
                between(date_pill(&day, theme).boxed(), room)
            }
            Some(RowVm::Unread(text)) => {
                let room = [sizes.unread_bar_top, sizes.unread_bar_bottom];
                between(unread_bar(&text, theme).boxed(), room)
            }
            Some(RowVm::Message(m)) => message_row(s, chat_id, &m, theme).boxed(),
            Some(RowVm::Sponsored(sp)) => sponsored_view(&sp, theme).boxed(),
        };
        let under = if idx == 0 { sizes.list_bottom } else { 0.0 };
        let shown = sized_box(shown).padding(Padding::bottom(Length::px(under)));
        measured(shown.width(Dim::Stretch), idx, &s.heights)
    })
    .direction(ScrollDirection::BottomToTop)
    .jump_to(jump_to)
    .on_scroll(move |s: &mut AppState, range: std::ops::Range<usize>| {
        let before = s.is_at_bottom();
        s.seen_from = range.start;
        // Counted from the bottom here, from the top in the session
        for row in [range.end, range.start + 1] {
            if let Some(action) = s.session.row_shown(row_count.saturating_sub(row)) {
                s.dispatch(action);
            }
        }
        if s.is_at_bottom() == before {
            xilem::core::MessageResult::Nop
        } else {
            xilem::core::MessageResult::Action(())
        }
    });
    let timeline = pointer_area(timeline, |s: &mut AppState, event| {
        if let AreaEvent::At(list) = event {
            s.reacting.messages_at(list);
        }
    });

    let (mut header, mut pinned) = (Some(header), pinned_strip);
    let places = state.settings.theme.panels.clone();
    // Their lines are over what is next to them
    let out = sizes.edge_out > 0.0;
    let mut bars = |state: &mut AppState, side| -> Vec<Any> {
        let panels = state.session.panels_at(&places, side).into_iter();
        let drawn = panels.filter_map(|panel| {
            let size = Some(places.get(panel).size);
            Some(match panel {
                Panel::Header => chat_bar(header.take()?, size, side, theme),
                Panel::Pinned => chat_bar(pinned.take()?, size, side, theme),
                Panel::Composer => composer_view(state, side, theme),
                _ => return None,
            })
        });
        let edge = match side {
            Side::Top => UnitPoint::TOP,
            _ => UnitPoint::BOTTOM,
        };
        // The first is at the edge of the chat
        let drawn = drawn.enumerate().map(|(at, view)| {
            let line = (out && at > 0).then(|| h_divider(theme).alignment(edge));
            zstack((view, line)).boxed()
        });
        drawn.collect()
    };
    let over = bars(state, Side::Top);
    let mut under = bars(state, Side::Bottom);
    under.reverse();
    let line = |shown: bool, at| (out && shown).then(|| h_divider(theme).alignment(at));
    let lines = (
        line(!over.is_empty(), UnitPoint::TOP),
        line(!under.is_empty(), UnitPoint::BOTTOM),
    );
    let notice = status_toast(state, ToastAt::Messages, theme);
    let notice = notice.alignment(UnitPoint::BOTTOM);
    let look = state.settings.theme.chat.corner_buttons;
    let corner_buttons = corner_buttons(&state.sliding, look, theme);
    let at_corners = at_corners(state, is_group, theme);
    let moving = frames(state.sliding.is_moving(), AppState::frame_passed);
    let messages = zstack((
        background(state),
        super::decorations(
            state,
            theme::decorations::Target::Chat,
            theme::decorations::Layer::Behind,
        ),
        timeline.with_place(false),
        super::decorations(
            state,
            theme::decorations::Target::Chat,
            theme::decorations::Layer::Above,
        ),
        at_corners,
        corner_buttons,
        moving,
        lines,
        notice,
    ))
    .alignment(UnitPoint::BOTTOM_RIGHT);

    flex_col((over, messages.flex(1.0), under))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .boxed()
}

/// What is in a bar that is `high` while `above` comes into it from over it or goes there: that is
/// `over` its place, of the height. `under` is right under that.
fn making_way(above: Any, under: Any, high: f64, over: f64) -> Any {
    let moved = |view: Any, by: f64| {
        let inside = sized_box(view).dims((Dim::Stretch, Length::px(high)));
        transformed(inside).translate((0.0, high * by))
    };
    clipped(zstack((moved(under, 1.0 - over), moved(above, -over)))).boxed()
}

/// What can be done with the selected messages.
fn selection_bar(vm: &SelectionBarVm, look: SelectionBar, theme: Theme) -> Any {
    let buttons = vm.buttons(look);
    let cancel = vm.cancel(look);
    let space = sized_box(label("")).flex(1.0);
    let sizes = theme.spacing;
    let (buttons, cancel, [gap, padding]) = if look == SelectionBar::Filled {
        let last = buttons.len().saturating_sub(1);
        let buttons = buttons.into_iter().enumerate().map(|(at, button)| {
            let count = button.count.unwrap_or_default();
            let ends = [at == 0, at == last];
            let press = act(button.op.action());
            selection_button(&button.label, &count, ends, &theme, press).boxed()
        });
        let cancel = selection_cancel(&cancel.label, &theme, act(cancel.op.action()));
        let gaps = [sizes.selection_gap; 2];
        (buttons.collect::<Vec<Any>>(), cancel.boxed(), gaps)
    } else {
        let button = |button: SelectionButtonVm| {
            let main = button.op == SelectionOp::Forward;
            text_button(button.label, main, theme, act(button.op.action())).boxed()
        };
        let buttons = buttons.into_iter().map(button);
        (buttons.collect(), button(cancel), [10.0, 14.0])
    };
    flex_row((buttons, space, cancel))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(gap))
        .padding(sides([padding, 0.0]))
        .boxed()
}

/// The buttons over the corner of the messages, as `look` says: unread reactions, unread mentions,
/// and down/return.
fn corner_buttons(
    vm: &Sliding,
    look: CornerButtons,
    theme: Theme,
) -> Vec<impl WidgetView<AppState> + use<>> {
    let sizes = theme.spacing;
    // Moved, for space around them would take the clicks on the messages; a box around what is
    // moved would stay where that was, and take those there
    let shown = vm.corner().into_iter().map(|(vm, place)| {
        let button = CornerButton {
            face: match vm.face {
                CornerFace::Sign(sign) => corner_button::CornerFace::Sign(sign),
                CornerFace::Icon(icon) => corner_button::CornerFace::Icon(icon.path()),
            },
            accent: vm.accent,
            count: vm.count,
            count_on_top: look == CornerButtons::Icons,
        };
        let from_below = matches!(vm.action, Action::ScrollDownOrReturn(_));
        let button = corner_button(button, theme, act(vm.action));
        let (size, left) = (sizes.corner_button, f64::from(place.left));
        let (right, bottom) = (sizes.corner_right, sizes.corner_bottom);
        let above = f64::from(place.below) * (size + sizes.corner_gap);
        let (beside, under) = if from_below {
            (0.0, (size + bottom) * left)
        } else {
            ((size + right) * left, 0.0)
        };
        transformed(button).translate((beside - right, under - bottom - above))
    });
    shown.collect()
}

/// `view` as a bar over or under the messages, with a line in it where the theme has none out of
/// it.
fn chat_bar(view: impl WidgetView<AppState>, high: Option<f32>, side: Side, theme: Theme) -> Any {
    if theme.spacing.edge_out > 0.0 {
        bar(view, high, theme).boxed()
    } else {
        across(view, high, side, theme).boxed()
    }
}

/// The strip of pinned messages.
fn pinned_strip(vm: &PinnedStripVm, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let bar = if vm.parts {
        Bar::Parts {
            shown: vm.count - 1 - vm.index,
            count: vm.count,
        }
    } else {
        Bar::Whole
    };
    let (size, action) = if vm.hides {
        (theme.spacing.strip_button, Action::HidePinned)
    } else {
        (
            theme.spacing.pinned_list,
            Action::Open(Open::PinnedMessages),
        )
    };
    let button = strip_button(vm.icon.path(), size, theme, act(action));
    let cycle = act(Action::CyclePinned);
    pinned(bar, &vm.label, &vm.snippet, button, theme, cycle)
}

/// `view` in the middle between messages, with this much `room` over and under it.
fn between(view: Any, [top, bottom]: [f64; 2]) -> Any {
    let room = Padding {
        top: Length::px(top),
        bottom: Length::px(bottom),
        ..Padding::ZERO
    };
    let line = zstack((view,)).padding(room);
    line.dims((Dim::Stretch, Dim::MaxContent)).boxed()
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

/// The composer at this `side` of the messages, as high as the theme says or as its text needs.
fn composer_view(state: &mut AppState, side: Side, theme: Theme) -> Any {
    let vm = state.session.composer_vm();
    let sizes = theme.spacing;

    let banner = vm.banner.map(|b| {
        let mark = if b.editing {
            Icon::EditFilled
        } else {
            Icon::ReplyFilled
        };
        let cancel = act(Action::CancelReplyEdit);
        let close = strip_button(Icon::Close.path(), sizes.strip_button, theme, cancel);
        banner(mark.path(), &b.title, &b.snippet, close, theme)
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
                Icon::Close.path(),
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
                let row = ActionRow {
                    icon: None,
                    title: format!("[{}] {}", r.label, r.title),
                    subtitle: r.description,
                };
                let send = act(Action::SendInlineResult(r.index));
                action_row(row, theme, Some(send))
            })
            .collect();
        let body = sized_box(scrolled(
            flex_col((
                error_row,
                flex_col(rows)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(Length::px(2.0)),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .padding(Padding::from_vh(Length::px(4.0), Length::px(8.0))),
        ))
        .height(Length::px(180.0));
        flex_col((separator(theme), header, separator(theme), body))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(0.0))
            .background_color(theme.palette.surface)
    });

    let text = state.session.composer.text.clone();
    let focus = state.focus_request(Input::Composer);
    let ctrl_enter = state.session.send_with_ctrl_enter();
    let (left, right) = buttons(state, Panel::Composer, theme);
    let text = text_box(text, vm.placeholder, theme, |s: &mut AppState, val| {
        s.dispatch(Action::SetComposerText(val));
    })
    .insert_newline(if ctrl_enter {
        InsertNewline::OnEnter
    } else {
        InsertNewline::OnShiftEnter
    })
    .on_enter(|s: &mut AppState, _| {
        if !s.session.send_with_ctrl_enter() {
            s.dispatch(Action::SendComposer);
        }
    })
    .with_class("composer")
    // Only as high as its text, to be in the middle
    .height(Dim::MaxContent);
    let text = focus_on(focus, text, |s: &mut AppState, focused| {
        s.focus_moved(Input::Composer, focused);
    })
    .tight()
    .hint(theme.faces.input);
    // As high as the panel until the text needs more; the buttons stay beside its last line
    let size = state.settings.theme.panels.get(Panel::Composer).size;
    let space = (f64::from(size) - sizes.composer_y * 2.0).max(0.0);
    let least = move || sized_box(label("")).dims((Length::ZERO, Length::px(space)));
    let row_of = |buttons: Vec<Any>| {
        let beside = flex_row(buttons)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(sizes.composer_gap));
        flex_row((least(), beside))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::ZERO)
    };
    let text = flex_row((least(), text.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::ZERO);
    let row = flex_row((row_of(left), text.flex(1.0), row_of(right)))
        .cross_axis_alignment(CrossAxisAlignment::End)
        .gap(Length::px(sizes.composer_gap))
        .padding(sides([sizes.composer_x, sizes.composer_y]));
    #[cfg(feature = "bot-keyboards")]
    let below = state.settings.theme.chat.bot_buttons == theme::chat::BotButtons::Wide;
    #[cfg(feature = "bot-keyboards")]
    let answers = vm.reply_keyboard.as_ref().filter(|_| below);
    #[cfg(feature = "bot-keyboards")]
    let answers = answers.map(|rows| bot_buttons::answers(rows, theme));
    #[cfg(not(feature = "bot-keyboards"))]
    let answers = None;
    // The nearest to the text last
    let mut strips = Vec::new();
    strips.extend(vm.autocomplete.map(|vm| hints::suggestions(vm, theme)));
    let preview = vm.link_preview.as_ref();
    strips.extend(preview.map(|vm| hints::link_preview(vm, theme)));
    strips.extend(inline_panel.map(WidgetView::boxed));
    #[cfg(feature = "bot-keyboards")]
    {
        strips.extend(vm.show_bot_start.then(|| hints::start(theme)));
        let answers = vm.reply_keyboard.filter(|_| !below);
        strips.extend(answers.map(|rows| hints::answers(rows, theme)));
    }
    strips.extend(banner.map(WidgetView::boxed));
    let line = chat_bar(row, None, side, theme);
    let column = |views| {
        flex_col(views)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::ZERO)
            .boxed()
    };
    // The line has its place whatever is beside it, or else a new strip would take the focus
    // out of its text
    if side == Side::Top {
        strips.reverse();
        let line = vec![line].into_iter().chain(answers).collect();
        column(vec![column(line), column(strips)])
    } else {
        let line = vec![line].into_iter().chain(answers).collect();
        column(vec![column(strips), column(line)])
    }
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
        .padding(sides([theme.spacing.lg, 6.0]))
        .width(Dim::Stretch)
}

#[cfg(test)]
mod tests;
