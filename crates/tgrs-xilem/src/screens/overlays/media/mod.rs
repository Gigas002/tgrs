//! Sticker picker, in-chat search, pinned messages, forum topics, and downloads overlays.

use tgrs_core::model::{format_short_timestamp, format_size};
use tgrs_xilem_ui::{
    atoms::{button::chip_button, label::muted_label},
    classes::ClassExt,
    molecules::action_row::action_row,
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{
        FlexExt, ObjectFit, button, flex_col, flex_row, image, label, sized_box, text_button,
        text_input,
    },
};

use crate::state::{ActiveOverlay, AppState, GuiCommand};

pub fn sticker_picker_body(
    state: &AppState,
    chat_id: i64,
    sets: Vec<tgrs_core::model::StickerSetEntry>,
    active_set: Option<tgrs_core::model::StickerSetEntry>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let set_rows: Vec<_> = sets
        .into_iter()
        .map(|set| {
            let id = set.id;
            let count = format!("{} stickers", set.size);
            action_row(set.title, Some(count), theme, move |s: &mut AppState| {
                s.send(GuiCommand::LoadStickerSet(id));
            })
        })
        .collect();

    let sticker_rows: Vec<_> = active_set
        .map(|set| {
            set.stickers
                .into_iter()
                .map(|st| {
                    let preview_brush = st.preview.as_ref().and_then(|p| state.preview_brush(p.id));
                    let title = if st.emoji.is_empty() {
                        format!("Sticker #{}", st.file_id)
                    } else {
                        st.emoji.clone()
                    };
                    let thumb = preview_brush.map(|brush| {
                        sized_box(image(brush).fit(ObjectFit::Contain))
                            .width(Length::px(56.0))
                            .height(Length::px(56.0))
                    });
                    let row_content = flex_row((
                        thumb,
                        flex_col((
                            label(title)
                                .text_size(theme.typography.body)
                                .color(theme.palette.text_primary),
                            muted_label("Click to send".to_owned(), theme),
                        ))
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .gap(Length::px(2.0))
                        .flex(1.0),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(Length::px(10.0))
                    .width(Dim::Stretch);

                    button(row_content, move |s: &mut AppState| {
                        if chat_id != 0 {
                            s.send(GuiCommand::SendSticker {
                                chat_id,
                                sticker: st.clone(),
                            });
                        }
                        s.overlay = ActiveOverlay::None;
                    })
                    .with_class("action-row")
                    .corner_radius(Length::px(8.0))
                    .padding(Padding::from_vh(Length::px(6.0), Length::px(10.0)))
                    .width(Dim::Stretch)
                })
                .collect()
        })
        .unwrap_or_default();

    flex_col((
        (!sticker_rows.is_empty())
            .then(|| flex_col(sticker_rows).gap(Length::px(theme.spacing.xs))),
        flex_col(set_rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.md))
}

pub fn search_messages_body(
    query: String,
    results: Vec<tgrs_core::model::MessageEntry>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let q_submit = query.clone();
    let rows: Vec<_> = results
        .into_iter()
        .map(|m| {
            let mid = m.id();
            let preview = m.pinned_strip_preview(80);
            let meta = format!("Message #{mid} · {}", format_short_timestamp(m.timestamp()));
            action_row(preview, Some(meta), theme, move |s: &mut AppState| {
                s.overlay = ActiveOverlay::None;
                s.jump_to_message(mid);
            })
        })
        .collect();

    flex_col((
        flex_row((
            text_input(query, |s: &mut AppState, val| {
                if let ActiveOverlay::SearchMessages { ref mut query, .. } = s.overlay {
                    *query = val;
                }
            })
            .placeholder("Search in chat…")
            .on_enter(|s: &mut AppState, val| {
                s.send(GuiCommand::SearchMessages(val));
            })
            .flex(1.0),
            text_button("Search", move |s: &mut AppState| {
                s.send(GuiCommand::SearchMessages(q_submit.clone()));
            }),
        ))
        .gap(Length::px(theme.spacing.xs)),
        flex_col(rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.sm))
}

pub fn global_search_body(
    query: String,
    results: Vec<tgrs_core::model::GlobalSearchHit>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let q_submit = query.clone();
    let rows: Vec<_> = results
        .into_iter()
        .map(|hit| {
            let cid = hit.chat_id;
            let mid = hit.message.id();
            let preview = hit.message.pinned_strip_preview(80);
            let meta = format!(
                "{} · {}",
                hit.chat_title,
                format_short_timestamp(hit.message.timestamp())
            );
            action_row(preview, Some(meta), theme, move |s: &mut AppState| {
                s.overlay = ActiveOverlay::None;
                if cid == s.store.open_chat_id_i64() {
                    s.jump_to_message(mid);
                } else {
                    s.pending_jump = Some((cid, mid));
                    s.send(GuiCommand::OpenChat(cid));
                }
            })
        })
        .collect();

    flex_col((
        flex_row((
            text_input(query, |s: &mut AppState, val| {
                if let ActiveOverlay::GlobalSearch { ref mut query, .. } = s.overlay {
                    *query = val;
                }
            })
            .font(theme.font_family())
            .placeholder("Search across all chats…")
            .on_enter(|s: &mut AppState, val| {
                s.send(GuiCommand::SearchGlobalMessages(val));
            })
            .flex(1.0),
            text_button("Search", move |s: &mut AppState| {
                s.send(GuiCommand::SearchGlobalMessages(q_submit.clone()));
            }),
        ))
        .gap(Length::px(theme.spacing.xs)),
        flex_col(rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.sm))
}

pub fn pinned_messages_body(
    messages: Vec<tgrs_core::model::MessageEntry>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = messages
        .into_iter()
        .map(|m| {
            let mid = m.id();
            let meta = format!("#{mid} · {}", format_short_timestamp(m.timestamp()));
            action_row(
                m.pinned_strip_preview(80),
                Some(meta),
                theme,
                move |s: &mut AppState| {
                    s.overlay = ActiveOverlay::None;
                    s.jump_to_message(mid);
                },
            )
        })
        .collect();
    flex_col(rows).gap(Length::px(theme.spacing.xs))
}

pub fn topics_body(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let mut items: Vec<(Option<i32>, String, Option<String>)> = vec![(
        None,
        "All messages".to_owned(),
        Some("Show every topic".to_owned()),
    )];
    for topic in state.store.open_chat_topics_snapshot() {
        let sub = (topic.unread_count > 0).then(|| format!("{} unread", topic.unread_count));
        items.push((Some(topic.topic_id), topic.name, sub));
    }
    let rows: Vec<_> = items
        .into_iter()
        .map(|(tid, name, sub)| {
            action_row(name, sub, theme, move |s: &mut AppState| {
                s.send(GuiCommand::SelectTopic(tid));
                s.overlay = ActiveOverlay::None;
            })
        })
        .collect();
    flex_col(rows).gap(Length::px(theme.spacing.xs))
}

pub fn downloads_body(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let transfers = state.store.transfers();
    let rows: Vec<_> = transfers
        .into_iter()
        .map(|t| {
            let fid = t.file_id;
            let sub = format!(
                "{} / {} · {:?}",
                format_size(t.downloaded),
                format_size(t.size),
                t.state
            );
            flex_row((
                flex_col((
                    label(t.name)
                        .text_size(theme.typography.body)
                        .color(theme.palette.text_primary),
                    muted_label(sub, theme),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .flex(1.0),
                chip_button("Pause".to_owned(), false, theme, move |s: &mut AppState| {
                    s.send(GuiCommand::PauseDownload(fid));
                }),
                chip_button(
                    "Cancel".to_owned(),
                    false,
                    theme,
                    move |s: &mut AppState| {
                        s.send(GuiCommand::CancelDownload(fid));
                    },
                ),
            ))
            .gap(Length::px(theme.spacing.xs))
        })
        .collect();

    let is_empty = rows.is_empty();
    flex_col((
        chip_button(
            "Clear finished".to_owned(),
            false,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::ClearFinishedDownloads);
            },
        ),
        (!is_empty).then(|| flex_col(rows).gap(Length::px(theme.spacing.xs))),
        is_empty.then(|| muted_label("No active or recent downloads".to_owned(), theme)),
    ))
    .gap(Length::px(theme.spacing.sm))
}
