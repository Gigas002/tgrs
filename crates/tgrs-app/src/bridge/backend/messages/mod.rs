//! Sending messages and acting on them.

use std::time::{Duration, Instant};

use tgrs_core::model::{ReportStep, TdMessageReplyToMessage};
use tgrs_tdlib::client::SendAs;

use super::Backend;
use crate::{
    bridge::types::{BackendCommand, BackendEvent, ReportRequest},
    photo,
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
        Ok(0) if count == 1 => (format!("Forwarded to {to}"), false),
        Ok(0) => (format!("Forwarded {count} messages to {to}"), false),
        Ok(failed) if failed == count => (format!("Can't forward to {to}"), true),
        Ok(failed) => (
            format!("Forwarded {} of {count} messages to {to}", count - failed),
            true,
        ),
        Err(e) => (format!("Can't forward to {to}: {e}"), true),
    }
}

impl Backend {
    /// Tells the open chat we're typing, if the settings let us and it's time to.
    pub(super) fn typing(&self, now: Instant) {
        let store = &self.store;
        let chat_id = store.open_chat_id_i64();
        if !self.config.privacy.send_typing
            || chat_id == 0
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
        let reply = |reply_to: Option<i64>| {
            reply_to.map(|message_id| TdMessageReplyToMessage {
                chat_id: 0,
                message_id,
            })
        };
        match command {
            BackendCommand::SendMessage {
                text,
                reply_to,
                edit_id,
                silent,
            } => {
                let text = text.trim().to_owned();
                if text.is_empty() {
                    return;
                }
                if let Some(id) = edit_id {
                    self.send.run(async move {
                        if let Err(e) = this.requests.edit_message(id, text).await {
                            this.error(format!("Not edited: {}", e.message));
                        }
                        this.changed(true, true);
                    });
                    return;
                }
                if chat_id == 0 {
                    return;
                }
                self.typing.lock().unwrap().reset();
                let reply_to = reply(reply_to);
                self.send.run(async move {
                    this.store.set_send_silently(silent);
                    if let Err(e) = this
                        .requests
                        .send_message(text, chat_id, topic, reply_to)
                        .await
                    {
                        this.error(format!("Message not sent: {}", e.message));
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
            } => {
                if chat_id == 0 {
                    self.status("Open a chat before sending files.");
                    return;
                }
                let reply_to = reply(reply_to);
                self.send.run(async move {
                    let many = paths.len() > 1;
                    let paths = this.photos_to_send(paths, send_as).await;
                    this.store.set_send_silently(silent);
                    // It sends a single file on its own, not as an album
                    if let Err(e) = this
                        .requests
                        .send_album(paths, caption, chat_id, topic, reply_to, send_as)
                        .await
                    {
                        let what = if many { "Files" } else { "File" };
                        this.error(format!("{what} not sent: {}", e.message));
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
                let reply_to = reply(reply_to);
                self.send.run(async move {
                    this.store.set_send_silently(silent);
                    if let Err(e) = this
                        .requests
                        .send_sticker(&sticker, chat_id, topic, reply_to)
                        .await
                    {
                        this.error(format!("Sticker not sent: {}", e.message));
                    }
                    this.changed(true, true);
                });
            }
            BackendCommand::SendInlineResult {
                chat_id,
                query_id,
                result_id,
                reply_to,
                silent,
            } => {
                let reply_to = reply(reply_to);
                self.send.run(async move {
                    this.store.set_send_silently(silent);
                    if let Err(e) = this
                        .requests
                        .send_inline_query_result(chat_id, topic, reply_to, query_id, result_id)
                        .await
                    {
                        this.error(format!("Not sent: {}", e.message));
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
                    this.error(format!("Can't save the draft: {}", e.message));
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
                    this.error(format!("Can't react: {}", e.message));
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
            } => self.send.run(async move {
                let count = message_ids.len();
                let result = this
                    .requests
                    .forward_messages(to_chat_id, from_chat_id, message_ids, send_copy)
                    .await
                    .map_err(|e| e.message);
                let to = this
                    .store
                    .chat_state(to_chat_id)
                    .map_or_else(|| "the chat".to_owned(), |chat| chat.title);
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
                self.error(format!("Photos not converted: {e}"));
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
            } => match requests.set_pinned(chat_id, message_id, pin).await {
                Ok(()) => self.status(if pin {
                    "Message pinned"
                } else {
                    "Message unpinned"
                }),
                Err(e) => {
                    let verb = if pin { "pin" } else { "unpin" };
                    self.error(format!("Can't {verb}: {}", e.message));
                }
            },
            BackendCommand::CopyMessageLink {
                chat_id,
                message_id,
            } => match requests.message_link(chat_id, message_id).await {
                Ok(link) => self.copy(link, "Message link copied").await,
                Err(e) => self.error(format!("No link: {}", e.message)),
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
                Err(e) => self.error(format!("Can't react: {}", e.message)),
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
                        self.status("Reported. Thank you.");
                    }
                    self.emit(BackendEvent::ReportStepped(step));
                }
                Err(e) => self.emit(BackendEvent::ReportFailed(format!(
                    "Can't report: {}",
                    e.message
                ))),
            },
            BackendCommand::LoadStickerSets => match requests.get_sticker_sets().await {
                Ok(sets) => self.emit(BackendEvent::StickerSetsLoaded(sets)),
                Err(e) => self.error(format!("No stickers: {}", e.message)),
            },
            BackendCommand::LoadStickerSet(set_id) => {
                match requests.get_sticker_set(set_id).await {
                    Ok(set) => self.emit(BackendEvent::StickerSetLoaded(set)),
                    Err(e) => self.error(format!("No stickers: {}", e.message)),
                }
            }
            other => unreachable!("{other:?} isn't about a message"),
        }
    }
}
