//! The albums at the end of the chats in view: a chat tells only its last message, and the rest of
//! its album is asked for.

use std::{
    collections::HashMap,
    ops::Range,
    time::{Duration, Instant},
};

use tgrs_core::model::MessageEntry;

#[cfg(test)]
mod tests;

/// How long nothing more of an album has to come until the rest of it is asked for: its messages
/// come one after another.
const COMPLETE: Duration = Duration::from_millis(500);

/// The albums at the end of the chats that were in view.
#[derive(Debug, Default)]
pub struct LastAlbums {
    /// Which rows of the chat list are in view.
    pub(super) rows: Range<usize>,
    /// By their chats.
    known: HashMap<i64, Album>,
}

/// What is known of an album.
#[derive(Debug)]
struct Album {
    id: i64,
    /// Its messages, the last of the chat among them.
    messages: Vec<MessageEntry>,
    /// The chat's last message, for which the rest wasn't asked for yet, and when it will be.
    asks: Option<(i64, Instant)>,
}

impl Album {
    /// Adds `message`, or replaces the older one it is. Says whether it is new.
    fn add(&mut self, message: &MessageEntry) -> bool {
        match self
            .messages
            .binary_search_by_key(&message.id(), MessageEntry::id)
        {
            Ok(at) => {
                self.messages[at] = message.clone();
                false
            }
            Err(at) => {
                self.messages.insert(at, message.clone());
                true
            }
        }
    }
}

impl LastAlbums {
    /// The chats in view end with these messages at `now`.
    pub(super) fn follow<'a>(
        &mut self,
        ends: impl IntoIterator<Item = (i64, &'a MessageEntry)>,
        now: Instant,
    ) {
        for (chat_id, last) in ends {
            let Some(id) = last.media_album_id() else {
                self.known.remove(&chat_id);
                continue;
            };
            let album = self.known.entry(chat_id).or_insert_with(|| Album {
                id,
                messages: Vec::new(),
                asks: None,
            });
            if album.id != id {
                album.id = id;
                album.messages.clear();
            }
            // Those after it were deleted
            album.messages.retain(|message| message.id() <= last.id());
            let has_picture = last.media().is_some_and(|m| m.minithumbnail.is_some());
            if album.add(last) && has_picture {
                album.asks = Some((last.id(), now + COMPLETE));
            }
        }
    }

    /// When the next one is to be asked for.
    pub(super) fn next_change(&self) -> Option<Instant> {
        let asks = self.known.values().filter_map(|album| album.asks);
        asks.map(|(_, at)| at).min()
    }

    /// The chats of which the rest of an album is asked for at `now`, and their last messages.
    pub(super) fn ask(&mut self, now: Instant) -> Vec<(i64, i64)> {
        let due = self.known.iter_mut().filter_map(|(chat_id, album)| {
            let (last, _) = album.asks.take_if(|(_, at)| *at <= now)?;
            Some((*chat_id, last))
        });
        due.collect()
    }

    /// These messages are around the end of a chat.
    pub(super) fn loaded(&mut self, chat_id: i64, messages: &[MessageEntry]) {
        let Some(album) = self.known.get_mut(&chat_id) else {
            return;
        };
        for message in messages {
            if message.media_album_id() == Some(album.id) {
                album.add(message);
            }
        }
    }

    /// The messages of the album that `last` of this chat is in, oldest first; nothing if no
    /// other one is known.
    pub(super) fn of(&self, chat_id: i64, last: &MessageEntry) -> &[MessageEntry] {
        let album = self.known.get(&chat_id);
        album
            .filter(|album| last.media_album_id() == Some(album.id) && album.messages.len() > 1)
            .map_or(&[], |album| &album.messages)
    }
}
