//! The composer: the reply/edit banner, the inline-bot results, the Emoji / Stickers /
//! GIFs picker, and the buttons' states.

use std::path::PathBuf;
use tgrs_i18n::t;

use tgrs_core::model::{InlineResultKind, StickerEntry};

use crate::session::{Session, composer::PickerTab};

/// Emoji offered by the picker.
pub const QUICK_EMOJIS: &[&str] = &[
    "😀", "😂", "🥰", "😎", "🤔", "😮", "😢", "😡", "👍", "👎", "❤️", "🔥", "🎉", "✨", "⚡", "🚀",
    "🙏", "👏", "🤝", "💯", "🦀", "🐧", "💻", "🎨", "📌", "📎", "🔍", "🔔", "✅", "❌", "⚠️", "💬",
];

/// `@gif` searches offered by the picker.
pub const QUICK_GIF_TOPICS: &[&str] = &[
    "trending",
    "funny",
    "cat",
    "sunset",
    "celebrate",
    "coding",
    "rust",
    "thumbs up",
    "applause",
    "mind blown",
];

/// Most characters of a message in the banner.
const BANNER_SNIPPET: usize = 120;
/// Results shown as a grid of pictures.
pub(in crate::session) const GRID_RESULTS: usize = 24;
/// Results shown as a list.
const LIST_RESULTS: usize = 12;

/// The banner above the composer while replying or editing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannerVm {
    /// `Editing message #N` or `Replying to #N: …`.
    pub text: String,
    /// It is an edit (cancelling clears the text).
    pub editing: bool,
    /// `Edit message`, or `Reply to` who wrote the other message.
    pub title: String,
    /// What that message says, shortened.
    pub snippet: String,
}

/// One inline-bot result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineResultVm {
    /// Its index, for [`Action::SendInlineResult`](crate::session::Action::SendInlineResult).
    pub index: usize,
    /// `[GIF] Title` in a list, the kind in a grid tile without a picture.
    pub label: String,
    /// The title.
    pub title: String,
    /// The description; may be empty.
    pub description: String,
    /// The downloaded picture.
    pub image: Option<PathBuf>,
    /// The downloaded GIF, to be played in its place.
    pub moving: Option<PathBuf>,
}

/// The inline-bot results above the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlinePanelVm {
    /// `INLINE BOT`.
    pub badge: &'static str,
    /// `@bot query`.
    pub title: String,
    /// `Loading…` while a request is in flight, `No results` when it found nothing.
    pub notice: Option<&'static str>,
    /// The last error.
    pub error: Option<String>,
    /// Draw the results as a grid of pictures.
    pub grid: bool,
    /// The results.
    pub results: Vec<InlineResultVm>,
}

/// A picker tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerTabVm {
    /// The tab.
    pub tab: PickerTab,
    /// Its name.
    pub label: &'static str,
    /// It is shown.
    pub active: bool,
}

/// A sticker of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickerVm {
    /// The sticker (sent back to send it).
    pub sticker: StickerEntry,
    /// The downloaded picture.
    pub image: Option<PathBuf>,
    /// The downloaded sticker, to be played in its place, if it is one that moves.
    pub moving: Option<PathBuf>,
    /// The emoji shown without a picture.
    pub emoji: String,
}

/// A sticker set of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickerSetVm {
    /// The set.
    pub id: i64,
    /// Its name.
    pub title: String,
    /// It is shown.
    pub active: bool,
}

/// The Emoji / Stickers / GIFs picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerVm {
    /// The tabs.
    pub tabs: Vec<PickerTabVm>,
    /// The tab shown.
    pub tab: PickerTab,
    /// The emoji.
    pub emojis: &'static [&'static str],
    /// The GIF tab's hint.
    pub gif_hint: &'static str,
    /// The GIF searches, labelled `@gif topic`: `(topic, label)`.
    pub gif_topics: Vec<(&'static str, String)>,
    /// The sticker sets.
    pub sets: Vec<StickerSetVm>,
    /// The shown set's stickers.
    pub stickers: Vec<StickerVm>,
}

/// One item inside the composer autocomplete popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutocompleteItemVm {
    /// Zero-based index passed back in [`crate::session::Action::AcceptAutocomplete`].
    pub index: usize,
    /// Primary display label (`@alice`, `#rust`, `🔥 :fire:`).
    pub label: String,
    /// Secondary detail text (full name or command description).
    pub detail: String,
    /// Whether this item is currently highlighted for keyboard accept.
    pub selected: bool,
}

/// The composer autocomplete popup above the input field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutocompleteVm {
    /// Matching suggestion rows.
    pub items: Vec<AutocompleteItemVm>,
}

/// Controls for a detected URL's WebPage preview above the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkPreviewBarVm {
    /// Detected URL displayed in the bar.
    pub url: String,
    /// Localized bar label (`Link preview`).
    pub label: &'static str,
    /// Localized toggle labels.
    pub disable_label: &'static str,
    /// Localized `Above text` label.
    pub above_label: &'static str,
    /// Localized `Small` label.
    pub small_label: &'static str,
    /// Current toggle states.
    pub is_disabled: bool,
    /// Show preview above message text.
    pub show_above_text: bool,
    /// Prefer compact small thumbnail.
    pub prefer_small_media: bool,
}

/// The composer as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposerVm {
    /// The text field's placeholder.
    pub placeholder: &'static str,
    /// The reply/edit banner.
    pub banner: Option<BannerVm>,
    /// Link preview controls when a URL is present in the draft.
    pub link_preview: Option<LinkPreviewBarVm>,
    /// Autocomplete suggestions (`@`, `#`, `/`, `:`), when active.
    pub autocomplete: Option<AutocompleteVm>,
    /// The inline-bot results.
    pub inline: Option<InlinePanelVm>,
    /// The picker, when open.
    pub picker: Option<PickerVm>,
    /// Active custom bot reply keyboard rows above the composer.
    #[cfg(feature = "bot-keyboards")]
    pub reply_keyboard: Option<Vec<Vec<String>>>,
    /// Show a `/start` CTA strip when opening an empty bot chat.
    #[cfg(feature = "bot-keyboards")]
    pub show_bot_start: bool,
}

impl Session {
    /// The composer as drawn.
    pub fn composer_vm(&self) -> ComposerVm {
        let c = &self.composer;
        let banner = match (c.editing, &c.reply_to) {
            (Some(id), _) => Some(BannerVm {
                title: t!("composer-edit-message").to_owned(),
                snippet: self
                    .timeline
                    .message(id)
                    .map(|m| m.pinned_strip_preview(BANNER_SNIPPET))
                    .unwrap_or_default(),
                text: t!("composer-editing-message", id = id),
                editing: true,
            }),
            (None, Some((id, quote))) => Some(BannerVm {
                title: self
                    .timeline
                    .message(*id)
                    .and_then(|m| self.store.sender_name(m.sender()))
                    .map_or_else(
                        || t!("composer-reply").to_owned(),
                        |name| t!("composer-reply-to", name = name),
                    ),
                snippet: quote.clone(),
                text: t!("composer-replying-to", id = id, quote = quote),
                editing: false,
            }),
            (None, None) => None,
        };
        let inline = c.inline_query.as_ref().map(|iq| {
            let grid = iq.response.as_ref().is_some_and(|r| {
                r.results.iter().any(|x| {
                    matches!(
                        x.kind,
                        InlineResultKind::Gif
                            | InlineResultKind::Photo
                            | InlineResultKind::Sticker
                            | InlineResultKind::Video
                    )
                })
            });
            let limit = if grid { GRID_RESULTS } else { LIST_RESULTS };
            let results: Vec<InlineResultVm> = iq
                .response
                .iter()
                .flat_map(|r| r.results.iter())
                .take(limit)
                .enumerate()
                .map(|(index, r)| InlineResultVm {
                    index,
                    label: if grid {
                        r.kind.label().to_owned()
                    } else {
                        format!("[{}] {}", r.kind.label(), r.title)
                    },
                    title: r.title.clone(),
                    description: r.description.clone(),
                    image: r
                        .preview
                        .as_ref()
                        .and_then(|p| self.media.path(p.id).cloned()),
                    moving: self.moving(r.animation.as_ref()),
                })
                .collect();
            InlinePanelVm {
                badge: t!("composer-inline-bot"),
                title: if iq.query.is_empty() {
                    format!("@{}", iq.bot_username)
                } else {
                    format!("@{} {}", iq.bot_username, iq.query)
                },
                notice: if iq.loading {
                    Some(t!("composer-loading"))
                } else if iq.error.is_none() && results.is_empty() {
                    Some(t!("composer-no-results"))
                } else {
                    None
                },
                error: iq.error.clone(),
                grid,
                results,
            }
        });
        let picker = c.picker.open.then(|| {
            let p = &c.picker;
            let active_id = p.active_set.as_ref().map(|s| s.id);
            PickerVm {
                tabs: [
                    (PickerTab::Emoji, t!("composer-emoji")),
                    (PickerTab::Stickers, t!("composer-stickers")),
                    (PickerTab::Gifs, t!("composer-gifs")),
                ]
                .into_iter()
                .map(|(tab, label)| PickerTabVm {
                    tab,
                    label,
                    active: tab == p.tab,
                })
                .collect(),
                tab: p.tab,
                emojis: QUICK_EMOJIS,
                gif_hint: t!("composer-gif-hint"),
                gif_topics: QUICK_GIF_TOPICS
                    .iter()
                    .map(|&t| (t, format!("@gif {t}")))
                    .collect(),
                sets: p
                    .sets
                    .iter()
                    .map(|s| StickerSetVm {
                        id: s.id,
                        title: s.title.clone(),
                        active: active_id == Some(s.id),
                    })
                    .collect(),
                stickers: p
                    .active_set
                    .iter()
                    .flat_map(|s| s.stickers.iter())
                    .map(|st| StickerVm {
                        image: st
                            .preview
                            .as_ref()
                            .or(st.preview_fallback.as_ref())
                            .and_then(|f| self.media.path(f.id).cloned()),
                        moving: self.moving(st.moving.as_ref()),
                        emoji: st.emoji.clone(),
                        sticker: st.clone(),
                    })
                    .collect(),
            }
        });
        let link_preview = c.detected_url.as_ref().map(|url| LinkPreviewBarVm {
            url: super::ellipsize(url, 48),
            label: t!("composer-link-preview"),
            disable_label: t!("composer-link-disable"),
            above_label: t!("composer-link-above"),
            small_label: t!("composer-link-small"),
            is_disabled: c.link_preview.is_disabled,
            show_above_text: c.link_preview.show_above_text,
            prefer_small_media: c.link_preview.prefer_small_media,
        });
        let autocomplete = self.composer_autocomplete().map(|(_, items)| {
            let sel = c.autocomplete_selected.min(items.len().saturating_sub(1));
            AutocompleteVm {
                items: items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| AutocompleteItemVm {
                        index,
                        label: item.label,
                        detail: item.detail,
                        selected: index == sel,
                    })
                    .collect(),
            }
        });
        #[cfg(feature = "bot-keyboards")]
        let reply_keyboard = self
            .timeline
            .messages
            .iter()
            .rev()
            .find_map(|m| match m.reply_markup()? {
                tgrs_core::model::ReplyMarkup::RemoveKeyboard => Some(None),
                tgrs_core::model::ReplyMarkup::ReplyKeyboard { rows, .. } => {
                    if self.dismissed_reply_keyboard_msg == Some(m.id()) {
                        Some(None)
                    } else {
                        Some(Some(rows.clone()))
                    }
                }
                tgrs_core::model::ReplyMarkup::InlineKeyboard(_) => None,
            })
            .flatten();
        #[cfg(feature = "bot-keyboards")]
        let show_bot_start = self.timeline.messages.is_empty()
            && self
                .store
                .chat_user(self.open_chat_id())
                .is_some_and(|u| u.kind == tgrs_core::model::UserKind::Bot);
        ComposerVm {
            placeholder: t!("composer-write-a-message"),
            banner,
            link_preview,
            autocomplete,
            inline,
            picker,
            #[cfg(feature = "bot-keyboards")]
            reply_keyboard,
            #[cfg(feature = "bot-keyboards")]
            show_bot_start,
        }
    }
}

#[cfg(test)]
mod tests;
