//! The menu of a message.

use tgrs_assets::Icon;
use tgrs_core::model::{ChatKind, MediaKind, MessageEntry};
use tgrs_i18n::t;

use super::{MenuItem, MenuVm, danger, item, listed};
use crate::{
    session::{Action, MessageOp, Session, text_selection::TextSelection},
    theme::menus::{Reactions, items::MessageItem},
};

/// Reactions offered at the top of a message's menu.
pub const QUICK_REACTIONS: [&str; 5] = ["👍", "❤️", "🔥", "🎉", "😂"];

/// Those over it: the first ones of Telegram's.
pub(in crate::session::view_model) const STRIP_REACTIONS: [&str; 7] =
    ["👍", "👎", "❤️", "🔥", "🥰", "👏", "😁"];

impl Session {
    pub(super) fn message_menu_vm(&self, msg: &MessageEntry) -> MenuVm {
        let id = msg.id();
        let op = |op: MessageOp| Action::Message(op, id);
        let selection = self.timeline.text_selection.as_ref();
        let selected = selection
            .filter(|s| s.message_id == id)
            .and_then(TextSelection::selected)
            .filter(|s| !s.trim().is_empty());
        let list = &self.config.menus.message;
        let items = listed(list, |entry, items| {
            items.extend(self.message_item(msg, selected, entry));
        });
        let strip = self.config.menus.reactions == Reactions::Strip;
        let reactions = if strip {
            STRIP_REACTIONS.as_slice()
        } else {
            QUICK_REACTIONS.as_slice()
        };
        MenuVm {
            reactions: reactions
                .iter()
                .map(|&e| (e, op(MessageOp::React(e.to_owned()))))
                .collect(),
            more_reactions: strip.then(|| op(MessageOp::LoadReactions)),
            items,
        }
    }

    /// The entry that `entry` stands for, with this text of the message `selected`; `None` where
    /// it has nothing to do.
    fn message_item(
        &self,
        msg: &MessageEntry,
        selected: Option<&str>,
        entry: MessageItem,
    ) -> Option<MenuItem> {
        let id = msg.id();
        let op = |op: MessageOp| Action::Message(op, id);
        let fitting = self.config.menus.fitting;
        let kind = msg.media().map(|media| media.kind);
        Some(match entry {
            // Quoting takes its place
            MessageItem::Reply if fitting && selected.is_some() => return None,
            MessageItem::Reply => item(Some(Icon::Reply), t!("menu-reply"), op(MessageOp::Reply)),
            MessageItem::Quote => {
                let quote = op(MessageOp::QuoteReply(selected?.to_owned()));
                let icon = if fitting { Icon::Reply } else { Icon::Quote };
                item(Some(icon), t!("menu-quote-reply"), quote)
            }
            MessageItem::CopySelected => {
                let label = self.words(
                    t!("menu-copy-selected-text"),
                    t!("menu-telegram-copy-selected-text"),
                );
                let copy = op(MessageOp::CopyText(selected?.to_owned()));
                item(Some(Icon::Copy), label, copy)
            }
            MessageItem::CopyText => {
                if selected.is_some() {
                    return None;
                }
                let copy = if fitting {
                    MessageOp::CopyText(self.words_of_row(msg)?)
                } else if msg.message_content_to_string().is_empty() {
                    return None;
                } else {
                    MessageOp::Copy
                };
                let label = self.words(t!("menu-copy-text"), t!("menu-telegram-copy-text"));
                item(Some(Icon::Copy), label, op(copy))
            }
            MessageItem::CopyCode => {
                msg.code_blocks_text()?;
                item(
                    Some(Icon::Code),
                    t!("menu-copy-code"),
                    op(MessageOp::CopyCode),
                )
            }
            MessageItem::Spoiler if msg.has_spoiler() => {
                let (icon, label) = if self.timeline.revealed_spoilers.contains(&id) {
                    (Icon::EyeOff, t!("menu-hide-spoiler"))
                } else {
                    (Icon::Eye, t!("menu-reveal-spoiler"))
                };
                item(Some(icon), label, op(MessageOp::ToggleSpoiler))
            }
            MessageItem::Edit if self.can_edit(msg) => {
                item(Some(Icon::Edit), t!("menu-edit"), op(MessageOp::Edit))
            }
            MessageItem::ReplaceMedia if self.can_edit(msg) && kind.is_some() => item(
                Some(Icon::Replace),
                t!("menu-replace-media"),
                op(MessageOp::ReplaceMedia),
            ),
            MessageItem::Forward if msg.can_be_forwarded() => item(
                Some(Icon::Forward),
                t!("menu-forward"),
                op(MessageOp::Forward),
            ),
            MessageItem::GoToReply => {
                self.replied_here(msg)?;
                item(
                    Some(Icon::Jump),
                    t!("menu-go-to-replied-message"),
                    op(MessageOp::GoToReply),
                )
            }
            MessageItem::OpenLink if !msg.links().is_empty() => item(
                Some(Icon::Link),
                t!("menu-open-link"),
                op(MessageOp::OpenLink),
            ),
            MessageItem::Pin if msg.is_pinned() => item(
                Some(Icon::Unpin),
                t!("menu-unpin"),
                op(MessageOp::TogglePin),
            ),
            MessageItem::Pin => item(Some(Icon::Pin), t!("menu-pin"), op(MessageOp::PinPrompt)),
            MessageItem::Select => {
                item(Some(Icon::Select), t!("menu-select"), op(MessageOp::Select))
            }
            MessageItem::CopyLink if !fitting || self.has_links() => {
                let telegram = match self.store.open_chat_kind() {
                    Some(ChatKind::Channel) => t!("menu-telegram-copy-post-link"),
                    _ => t!("menu-telegram-copy-message-link"),
                };
                let label = self.words(t!("menu-copy-message-link"), telegram);
                item(Some(Icon::Link), label, op(MessageOp::CopyLink))
            }
            MessageItem::MoreReactions if self.config.menus.reactions == Reactions::Inside => item(
                Some(Icon::Emoji),
                t!("menu-more-reactions"),
                op(MessageOp::LoadReactions),
            ),
            MessageItem::Report if !self.is_own(msg) => {
                let person = matches!(
                    self.store.open_chat_kind(),
                    Some(ChatKind::Private | ChatKind::Secret | ChatKind::Saved)
                );
                if fitting && person {
                    return None;
                }
                item(Some(Icon::Report), t!("menu-report"), op(MessageOp::Report))
            }
            #[cfg(feature = "timed-ttl")]
            MessageItem::SeenBy if self.is_own(msg) => {
                item(Some(Icon::Eye), t!("menu-seen-by"), op(MessageOp::SeenBy))
            }
            #[cfg(feature = "contacts")]
            MessageItem::ContactChat if msg.contact()?.user_id != 0 => item(
                Some(Icon::Chat),
                t!("menu-open-contact-chat"),
                op(MessageOp::OpenContactChat),
            ),
            #[cfg(feature = "contacts")]
            MessageItem::AddContact => {
                msg.contact()?;
                item(
                    Some(Icon::AddContact),
                    t!("menu-add-contact"),
                    op(MessageOp::AddContactFromMessage),
                )
            }
            #[cfg(feature = "contacts")]
            MessageItem::CopyPhone => {
                let phone = msg.contact()?.phone_number.clone();
                let copy = op(MessageOp::CopyText(phone));
                item(Some(Icon::Copy), t!("menu-copy-phone-number"), copy)
            }
            // It asks first
            MessageItem::Delete => item(
                Some(Icon::Delete),
                t!("question-delete-yes"),
                op(MessageOp::DeletePrompt),
            ),
            MessageItem::DeleteForMe => danger(
                Some(Icon::Delete),
                t!("menu-delete-for-me"),
                op(MessageOp::Delete(false)),
            ),
            MessageItem::DeleteForEveryone => danger(
                Some(Icon::Delete),
                t!("menu-delete-for-everyone"),
                op(MessageOp::Delete(true)),
            ),
            MessageItem::OpenMedia
            | MessageItem::SaveMedia
            | MessageItem::CopyImage
            | MessageItem::CopyFilename
            | MessageItem::ShowInFolder => return self.file_item(msg, entry),
            _ => return None,
        })
    }

    /// As [`Self::message_item`], of the entries about its file.
    fn file_item(&self, msg: &MessageEntry, entry: MessageItem) -> Option<MenuItem> {
        let media = msg.media()?;
        let fitting = self.config.menus.fitting;
        let plain_file = !matches!(media.kind, MediaKind::Photo | MediaKind::Sticker);
        let (icon, label, op) = match entry {
            MessageItem::OpenMedia => (Icon::Photo, t!("menu-open-media"), MessageOp::OpenMedia),
            MessageItem::SaveMedia => {
                let label = self.words(t!("menu-save-media"), t!("menu-telegram-save-media"));
                (Icon::Download, label, MessageOp::SaveMedia)
            }
            MessageItem::CopyImage
                if match media.kind {
                    MediaKind::Photo => true,
                    MediaKind::Sticker | MediaKind::Animation => !fitting,
                    _ => false,
                } =>
            {
                let label = self.words(t!("menu-copy-image"), t!("menu-telegram-copy-image"));
                (Icon::Copy, label, MessageOp::CopyImage)
            }
            MessageItem::CopyFilename
                if if fitting {
                    plain_file && !media.file_name.is_empty()
                } else {
                    !media.suggested_file_name().is_empty()
                } =>
            {
                let label = self.words(t!("menu-copy-filename"), t!("menu-telegram-copy-filename"));
                (Icon::Copy, label, MessageOp::CopyFilename)
            }
            MessageItem::ShowInFolder
                if !fitting || plain_file && self.store.has_file(&media.file) =>
            {
                let label = self.words(
                    t!("menu-show-in-folder"),
                    t!("menu-telegram-show-in-folder"),
                );
                (Icon::Folder, label, MessageOp::ShowInFolder)
            }
            _ => return None,
        };
        Some(item(Some(icon), label, Action::Message(op, msg.id())))
    }

    /// Whether there are links to the messages of the open chat: to those of channels and
    /// supergroups there are.
    fn has_links(&self) -> bool {
        match self.store.open_chat_kind() {
            Some(ChatKind::Channel) => true,
            Some(ChatKind::Group) => self.open_chat_id() < -1_000_000_000_000,
            _ => false,
        }
    }

    /// What was written in the message, or in one of its album.
    fn words_of_row(&self, msg: &MessageEntry) -> Option<String> {
        let row = self.timeline.ids_of_row(msg.id()).into_iter();
        let mut row = row.filter_map(|id| self.timeline.message(id));
        row.find_map(|msg| {
            let text = msg.caption();
            let text = text.unwrap_or_else(|| msg.message_content_to_string());
            (!text.is_empty()).then_some(text)
        })
    }
}
