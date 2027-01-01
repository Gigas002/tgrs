//! Sending messages and acting on them.

use std::time::{Duration, Instant};
use tgrs_i18n::t;

use tgrs_client::{Destination, ForwardOptions, PinOptions, SendAs};
use tgrs_core::model::ReportStep;

use super::Backend;
use crate::{
    bridge::types::{BackendCommand, BackendEvent, ReportRequest},
    photo,
    theme::sounds::SoundEvent,
};

#[cfg(test)]
mod tests;

/// How often typing is repeated while it goes on; Telegram shows it for 5 seconds.
const TYPING_INTERVAL: Duration = Duration::from_secs(4);

/// When and where typing was last told, to repeat it only every few seconds.
#[derive(Debug, Default)]
pub(super) struct TypingNotice(Option<(i64, Option<i32>, Instant)>);

impl TypingNotice {
    /// Whether typing in `chat_id` (and `topic_id`) should be told `now`: once every
    /// [`TYPING_INTERVAL`], or right away in another chat.
    pub(super) fn due(&mut self, chat_id: i64, topic_id: Option<i32>, now: Instant) -> bool {
        let due = self.0.is_none_or(|(chat, topic, at)| {
            chat != chat_id || topic != topic_id || now.duration_since(at) >= TYPING_INTERVAL
        });
        if due {
            self.0 = Some((chat_id, topic_id, now));
        }
        due
    }

    /// Typing is told again after a message is sent.
    pub(super) fn reset(&mut self) {
        self.0 = None;
    }
}

/// What to tell after forwarding `count` messages to the chat named `to`, of which TDLib
/// says how many failed.
pub(super) fn forward_status(
    to: &str,
    count: usize,
    result: Result<usize, String>,
) -> (String, bool) {
    match result {
        Ok(0) if count == 1 => (t!("messages-forwarded-to", to = to), false),
        Ok(0) => (t!("messages-forwarded-many", count = count, to = to), false),
        Ok(failed) if failed == count => (t!("messages-cant-forward-to", to = to), true),
        Ok(failed) => (
            t!(
                "messages-forwarded-some",
                done = count - failed,
                count = count,
                to = to
            ),
            true,
        ),
        Err(e) => (
            t!(
                "messages-cant-forward-to-because",
                to = to,
                error = e.to_string()
            ),
            true,
        ),
    }
}

impl Backend {
    /// Tells the open chat we're typing when it's time to.
    pub(super) fn typing(&self, now: Instant) {
        let store = &self.store;
        let chat_id = store.open_chat_id_i64();
        if chat_id == 0
            || !self
                .typing
                .lock()
                .unwrap()
                .due(chat_id, store.open_topic_id(), now)
        {
            return;
        }
        let (requests, topic) = (self.requests.clone(), store.open_send_topic());
        self.send
            .run(async move { requests.send_typing(chat_id, topic).await });
    }

    /// Queues something to send, to the chat and topic open now.
    pub(super) fn queue_send(&self, command: BackendCommand) {
        let this = self.clone();
        let chat_id = self.store.open_chat_id_i64();
        let topic = self.store.open_send_topic();
        let destination =
            |reply_to, reply_quote, silent, link_preview, media_spoiler| Destination {
                chat_id,
                topic,
                reply_to,
                reply_quote,
                silent,
                link_preview,
                media_spoiler,
            };
        match command {
            BackendCommand::SendMessage {
                text,
                reply_to,
                reply_quote,
                edit_id,
                silent,
                link_preview,
            } => {
                let text = text.trim().to_owned();
                if let Some(id) = edit_id {
                    self.send.run(async move {
                        if let Err(e) = this.requests.edit_message(id, text).await {
                            this.error(t!("messages-not-edited", error = e.message));
                        }
                        this.changed(true, true);
                    });
                    return;
                }
                if text.is_empty() {
                    return;
                }
                if chat_id == 0 {
                    return;
                }
                self.typing.lock().unwrap().reset();
                let to = destination(reply_to, reply_quote, silent, link_preview, false);
                self.send.run(async move {
                    if let Err(e) = this.requests.send_message(to, text).await {
                        this.error(t!("messages-message-not-sent", error = e.message));
                    } else if !silent {
                        this.sound.play(SoundEvent::Send);
                    }
                    this.changed(true, true);
                });
            }
            BackendCommand::ReplaceMessageMedia {
                chat_id,
                message_id,
                path,
                send_as,
                caption,
            } => {
                self.send.run(async move {
                    let prepared = this.photos_to_send(vec![path.clone()], send_as).await;
                    let resolved = prepared.into_iter().next().unwrap_or(path);
                    match this
                        .requests
                        .edit_message_media(chat_id, message_id, resolved, send_as, caption)
                        .await
                    {
                        Ok(()) => this.status(t!("messages-media-replaced")),
                        Err(e) => {
                            this.error(t!("messages-media-replace-failed", error = e.message))
                        }
                    }
                    this.changed(true, true);
                });
            }
            BackendCommand::SendFiles {
                paths,
                send_as,
                caption,
                reply_to,
                silent,
                has_spoiler,
            } => {
                if chat_id == 0 {
                    self.status(t!("messages-open-a-chat-before-sending"));
                    return;
                }
                let to = destination(reply_to, None, silent, Default::default(), has_spoiler);
                self.send.run(async move {
                    let files = paths.len();
                    let paths = this.photos_to_send(paths, send_as).await;
                    if let Err(e) = this.requests.send_files(to, paths, caption, send_as).await {
                        this.error(t!(
                            "messages-files-not-sent",
                            count = files,
                            error = e.message
                        ));
                    } else if !silent {
                        this.sound.play(SoundEvent::Send);
                    }
                    this.changed(true, true);
                });
            }
            BackendCommand::SendSticker {
                sticker,
                reply_to,
                silent,
            } => {
                if chat_id == 0 {
                    return;
                }
                let to = destination(reply_to, None, silent, Default::default(), false);
                self.send.run(async move {
                    if let Err(e) = this.requests.send_sticker(to, &sticker).await {
                        this.error(t!("messages-sticker-not-sent", error = e.message));
                    } else if !silent {
                        this.sound.play(SoundEvent::Send);
                    }
                    this.changed(true, true);
                });
            }
            BackendCommand::SendInlineResult {
                query_id,
                result_id,
                reply_to,
                silent,
                ..
            } => {
                if chat_id == 0 {
                    return;
                }
                let to = destination(reply_to, None, silent, Default::default(), false);
                self.send.run(async move {
                    if let Err(e) = this
                        .requests
                        .send_inline_query_result(to, query_id, result_id)
                        .await
                    {
                        this.error(t!("messages-not-sent", error = e.message));
                    }
                    this.changed(true, true);
                });
            }
            BackendCommand::SaveDraft {
                chat_id,
                topic_id,
                text,
            } => self.send.run(async move {
                if let Err(e) = this.requests.set_draft(chat_id, topic_id, &text).await {
                    this.error(t!("messages-cant-save-the-draft", error = e.message));
                }
            }),
            BackendCommand::SetReaction {
                chat_id,
                message_id,
                emoji,
                add,
            } => self.send.run(async move {
                if let Err(e) = this
                    .requests
                    .set_reaction(chat_id, message_id, emoji, add)
                    .await
                {
                    this.error(t!("messages-cant-react", error = e.message));
                }
            }),
            BackendCommand::DeleteMessages {
                chat_id,
                message_ids,
                revoke,
            } => self.send.run(async move {
                this.requests
                    .delete_messages(chat_id, message_ids, revoke)
                    .await;
                this.changed(true, true);
            }),
            BackendCommand::ForwardMessages {
                from_chat_id,
                to_chat_id,
                message_ids,
                send_copy,
                drop_captions,
                topic,
                comment,
            } => self.send.run(async move {
                let count = message_ids.len();
                let options = ForwardOptions {
                    send_copy,
                    drop_captions,
                    topic,
                    comment,
                };
                let result = this
                    .requests
                    .forward_messages(to_chat_id, from_chat_id, message_ids, options)
                    .await
                    .map_err(|e| e.message);
                let to = this
                    .store
                    .chat_state(to_chat_id)
                    .map_or_else(|| t!("messages-the-chat").to_owned(), |chat| chat.title);
                let (text, failed) = forward_status(&to, count, result);
                this.emit(BackendEvent::Status(text, failed));
            }),
            other => unreachable!("{other:?} isn't sent"),
        }
    }

    /// `paths` ready to send `send_as`: images Telegram doesn't take as photos converted,
    /// as [`photo::prepare`] does. What couldn't be goes as a file, and a status says why.
    async fn photos_to_send(&self, paths: Vec<String>, send_as: SendAs) -> Vec<String> {
        let fallback = paths.clone();
        match tokio::task::spawn_blocking(move || photo::prepare(paths, send_as)).await {
            Ok((paths, problems)) => {
                if !problems.is_empty() {
                    self.error(problems.join("; "));
                }
                paths
            }
            Err(e) => {
                self.error(t!("messages-photos-not-converted", error = e.to_string()));
                fallback
            }
        }
    }

    pub(super) async fn query_inline_bot(
        &self,
        chat_id: i64,
        bot_username: String,
        query: String,
        offset: String,
    ) {
        match self
            .requests
            .query_inline_bot(chat_id, &bot_username, &query, &offset)
            .await
        {
            Ok(response) => self.emit(BackendEvent::InlineResultsLoaded(response)),
            Err(e) => self.emit(BackendEvent::InlineQueryFailed {
                bot_username,
                query,
                message: e.message,
            }),
        }
    }

    /// What's done to a message without sending one, and what the pickers show.
    pub(super) async fn run_message(&self, command: BackendCommand) {
        let requests = &self.requests;
        match command {
            BackendCommand::PinMessage {
                chat_id,
                message_id,
                pin,
                silent,
                only_for_self,
            } => match requests
                .set_pinned(
                    chat_id,
                    message_id,
                    pin,
                    PinOptions {
                        silent,
                        only_for_self,
                    },
                )
                .await
            {
                Ok(()) => self.status(if pin {
                    t!("messages-message-pinned")
                } else {
                    t!("messages-message-unpinned")
                }),
                Err(e) => {
                    self.error(if pin {
                        t!("messages-pin-failed", error = e.message)
                    } else {
                        t!("messages-unpin-failed", error = e.message)
                    });
                }
            },
            BackendCommand::CopyMessageLink {
                chat_id,
                message_id,
            } => match requests.message_link(chat_id, message_id).await {
                Ok(link) => self.copy(link, t!("messages-message-link-copied")).await,
                Err(e) => self.error(t!("messages-no-link", error = e.message)),
            },
            BackendCommand::LoadReactions {
                chat_id,
                message_id,
            } => match requests.available_reactions(chat_id, message_id).await {
                Ok(emojis) => self.emit(BackendEvent::ReactionsLoaded {
                    chat_id,
                    message_id,
                    emojis,
                }),
                Err(e) => self.error(t!("messages-cant-react", error = e.message)),
            },
            BackendCommand::Report(ReportRequest {
                chat_id,
                message_ids,
                option_id,
                text,
            }) => match requests
                .report_chat(chat_id, &option_id, message_ids, &text)
                .await
            {
                Ok(step) => {
                    if step == ReportStep::Done {
                        self.status(t!("messages-reported-thank-you"));
                    }
                    self.emit(BackendEvent::ReportStepped(step));
                }
                Err(e) => self.emit(BackendEvent::ReportFailed(t!(
                    "messages-cant-report",
                    error = e.message
                ))),
            },
            BackendCommand::LoadStickerSets => match requests.get_sticker_sets().await {
                Ok(sets) => self.emit(BackendEvent::StickerSetsLoaded(sets)),
                Err(e) => self.error(t!("messages-no-stickers", error = e.message)),
            },
            BackendCommand::LoadStickerSet(set_id) => {
                match requests.get_sticker_set(set_id).await {
                    Ok(set) => self.emit(BackendEvent::StickerSetLoaded(set)),
                    Err(e) => self.error(t!("messages-no-stickers", error = e.message)),
                }
            }
            other => unreachable!("{other:?} isn't about a message"),
        }
    }
}
