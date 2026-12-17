//! Thin Xilem adapter over [`tgrs_app::bridge`].
//!
//! Forwards Xilem [`GuiCommand`]s to the shared headless Tokio backend in
//! `tgrs-app`, translates [`tgrs_app::bridge::GuiEvent`] into Xilem's
//! [`MessageProxy<GuiEvent>`], and decodes local image/minithumbnail files
//! into Xilem [`ImageBrush`] frames.

use std::sync::Arc;

#[cfg(feature = "media-preview")]
use std::path::Path;

use qrcode::{Color as QrColor, QrCode};
use tgrs_app::{
    bridge::{self as shared, AuthAnswer as SharedAuthAnswer, AuthPrompt as SharedAuthPrompt},
    settings::SharedSettings,
};
use tgrs_tdlib::store::Store;
use tokio::sync::mpsc::UnboundedReceiver;
use xilem::core::MessageProxy;
#[cfg(feature = "media-preview")]
use xilem::{Blob, ImageBrush, ImageFormat, peniko::ImageData};

use crate::state::{AuthAnswer, AuthPrompt, GuiCommand, GuiEvent};

/// Runs the `logout` subcommand headlessly via [`tgrs_app::bridge::run_logout`].
pub fn run_logout(settings: &SharedSettings) -> Result<(), String> {
    shared::run_logout(settings)
}

/// Bridges the shared `tgrs-app` Tokio backend (live or `--demo`) to Xilem's
/// `MessageProxy<GuiEvent>`.
pub async fn run_backend(
    settings: SharedSettings,
    store: Arc<Store>,
    demo: bool,
    mut cmd_rx: UnboundedReceiver<GuiCommand>,
    proxy: MessageProxy<GuiEvent>,
) {
    let (shared_cmd_tx, mut shared_ev_rx) = shared::spawn_backend(settings, store, demo);

    let forward_proxy = proxy.clone();
    let tick_proxy = proxy.clone();
    let tick_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(120));
        loop {
            interval.tick().await;
            if tick_proxy.message(GuiEvent::AnimationTick).is_err() {
                break;
            }
        }
    });
    let ev_task = tokio::spawn(async move {
        while let Some(ev) = shared_ev_rx.recv().await {
            match ev {
                shared::GuiEvent::AuthPrompt(p) => {
                    let _ = forward_proxy.message(GuiEvent::AuthPrompt(map_prompt(p)));
                }
                shared::GuiEvent::AuthError(e) => {
                    let _ = forward_proxy.message(GuiEvent::AuthError(e));
                }
                shared::GuiEvent::StoreUpdated { sidebar, timeline } => {
                    let _ = forward_proxy.message(GuiEvent::StoreUpdated { sidebar, timeline });
                }
                shared::GuiEvent::Status(text, is_error) => {
                    let _ = forward_proxy.message(GuiEvent::Status(text, is_error));
                }
                shared::GuiEvent::FilesPicked(paths) => {
                    let _ = forward_proxy.message(GuiEvent::FilesPicked(paths));
                }
                shared::GuiEvent::SearchResults(r) => {
                    let _ = forward_proxy.message(GuiEvent::SearchResults(r));
                }
                shared::GuiEvent::GlobalSearchResults(r) => {
                    let _ = forward_proxy.message(GuiEvent::GlobalSearchResults(r));
                }
                shared::GuiEvent::JumpToMessage {
                    chat_id,
                    message_id,
                } => {
                    let _ = forward_proxy.message(GuiEvent::JumpToMessage {
                        chat_id,
                        message_id,
                    });
                }
                shared::GuiEvent::PinnedLoaded(m) => {
                    let _ = forward_proxy.message(GuiEvent::PinnedLoaded(m));
                }
                shared::GuiEvent::ReactionsLoaded {
                    chat_id,
                    message_id,
                    emojis,
                } => {
                    let _ = forward_proxy.message(GuiEvent::ReactionsLoaded {
                        chat_id,
                        message_id,
                        emojis,
                    });
                }
                shared::GuiEvent::SharedMediaLoaded {
                    chat_id,
                    filter,
                    items,
                    append,
                } => {
                    let _ = forward_proxy.message(GuiEvent::SharedMediaLoaded {
                        chat_id,
                        filter,
                        items,
                        append,
                    });
                }
                shared::GuiEvent::StickerSetsLoaded(s) => {
                    let _ = forward_proxy.message(GuiEvent::StickerSetsLoaded(s));
                }
                shared::GuiEvent::StickerSetLoaded(s) => {
                    let _ = forward_proxy.message(GuiEvent::StickerSetLoaded(s));
                }
                shared::GuiEvent::SessionsLoaded(s) => {
                    let _ = forward_proxy.message(GuiEvent::SessionsLoaded(s));
                }
                shared::GuiEvent::StorageLoaded(u) => {
                    let _ = forward_proxy.message(GuiEvent::StorageLoaded(u));
                }
                shared::GuiEvent::BlockedLoaded(b) => {
                    let _ = forward_proxy.message(GuiEvent::BlockedLoaded(b));
                }
                shared::GuiEvent::PrivacyLoaded(p) => {
                    let _ = forward_proxy.message(GuiEvent::PrivacyLoaded(p));
                }
                shared::GuiEvent::NotificationSettingsLoaded(n) => {
                    let _ = forward_proxy.message(GuiEvent::NotificationSettingsLoaded(n));
                }
                shared::GuiEvent::FileReady { file_id, path } => {
                    #[cfg(feature = "media-preview")]
                    {
                        let p = forward_proxy.clone();
                        tokio::task::spawn_blocking(move || {
                            if let Some(frames) = decode_image_frames(&path) {
                                let _ = p.message(GuiEvent::PreviewDecoded { file_id, frames });
                            }
                        });
                    }
                    #[cfg(not(feature = "media-preview"))]
                    let _ = (file_id, path);
                }
                shared::GuiEvent::InlineResultsLoaded(r) => {
                    let _ = forward_proxy.message(GuiEvent::InlineResultsLoaded(r));
                }
                shared::GuiEvent::InlineQueryFailed {
                    bot_username,
                    query,
                    message,
                } => {
                    let _ = forward_proxy.message(GuiEvent::InlineQueryFailed {
                        bot_username,
                        query,
                        message,
                    });
                }
            }
        }
    });

    while let Some(cmd) = cmd_rx.recv().await {
        match cmd {
            GuiCommand::DecodeMinithumbnail {
                message_id,
                base64_jpeg,
            } => {
                #[cfg(feature = "media-preview")]
                {
                    let p = proxy.clone();
                    tokio::task::spawn_blocking(move || {
                        if let Some(brush) = decode_minithumbnail(&base64_jpeg) {
                            let _ = p.message(GuiEvent::MinithumbnailDecoded { message_id, brush });
                        }
                    });
                }
                #[cfg(not(feature = "media-preview"))]
                let _ = (message_id, base64_jpeg);
            }
            GuiCommand::ClearFinishedDownloads | GuiCommand::ConfirmSession(_) => {}
            other => {
                if let Some(mapped) = map_command(other) {
                    let _ = shared_cmd_tx.send(mapped);
                }
            }
        }
    }
    ev_task.abort();
    tick_task.abort();
}

fn map_prompt(prompt: SharedAuthPrompt) -> AuthPrompt {
    match prompt {
        SharedAuthPrompt::Connecting => AuthPrompt::Connecting,
        SharedAuthPrompt::Login => AuthPrompt::Login,
        SharedAuthPrompt::QrCode { link, .. } => {
            let qr_svg = QrCode::new(link.as_bytes())
                .map(|code| render_qr_svg(&code))
                .unwrap_or_default();
            AuthPrompt::QrCode { link, qr_svg }
        }
        SharedAuthPrompt::Code => AuthPrompt::Code,
        SharedAuthPrompt::EmailAddress => AuthPrompt::EmailAddress,
        SharedAuthPrompt::EmailCode => AuthPrompt::EmailCode,
        SharedAuthPrompt::Password => AuthPrompt::Password,
        SharedAuthPrompt::Registration => AuthPrompt::Registration,
        SharedAuthPrompt::Ready => AuthPrompt::Ready,
    }
}

fn map_answer(answer: AuthAnswer) -> SharedAuthAnswer {
    match answer {
        AuthAnswer::Phone(p) => SharedAuthAnswer::Phone(p),
        AuthAnswer::QrCode => SharedAuthAnswer::QrCode,
        AuthAnswer::Text(t) => SharedAuthAnswer::Text(t),
        AuthAnswer::Registration(f, l) => SharedAuthAnswer::Registration(f, l),
    }
}

fn map_command(cmd: GuiCommand) -> Option<shared::GuiCommand> {
    Some(match cmd {
        GuiCommand::Auth(a) => shared::GuiCommand::Auth(map_answer(a)),
        GuiCommand::OpenChat(id) => shared::GuiCommand::OpenChat(id),
        GuiCommand::LoadMoreHistory => shared::GuiCommand::LoadMoreHistory,
        GuiCommand::SelectTopic(t) => shared::GuiCommand::SelectTopic(t),
        GuiCommand::SendMessage {
            text,
            reply_to,
            edit_id,
            silent,
        } => shared::GuiCommand::SendMessage {
            text,
            reply_to,
            edit_id,
            silent,
        },
        GuiCommand::DeleteMessages {
            chat_id,
            message_ids,
            revoke,
        } => shared::GuiCommand::DeleteMessages {
            chat_id,
            message_ids,
            revoke,
        },
        GuiCommand::PinMessage {
            chat_id,
            message_id,
            pin,
        } => shared::GuiCommand::PinMessage {
            chat_id,
            message_id,
            pin,
        },
        GuiCommand::ForwardMessages {
            from_chat_id,
            message_ids,
            to_chat_id,
            send_copy,
        } => shared::GuiCommand::ForwardMessages {
            from_chat_id,
            to_chat_id,
            message_ids,
            send_copy,
        },
        GuiCommand::CopyText(text) => shared::GuiCommand::CopyText(text),
        GuiCommand::LoadReactions {
            chat_id,
            message_id,
        } => shared::GuiCommand::LoadReactions {
            chat_id,
            message_id,
        },
        GuiCommand::SetReaction {
            chat_id,
            message_id,
            emoji,
        } => shared::GuiCommand::SetReaction {
            chat_id,
            message_id,
            emoji,
        },
        GuiCommand::CopyMessageLink {
            chat_id,
            message_id,
        } => shared::GuiCommand::CopyMessageLink {
            chat_id,
            message_id,
        },
        GuiCommand::PickFiles => shared::GuiCommand::PickFiles,
        GuiCommand::PasteAttachment => shared::GuiCommand::PasteAttachment,
        GuiCommand::SendFiles {
            paths,
            send_as,
            caption,
        } => shared::GuiCommand::SendFiles {
            paths,
            send_as,
            caption,
        },
        GuiCommand::OpenMedia(id) => shared::GuiCommand::OpenMedia(id),
        GuiCommand::OpenMediaItem(m) => shared::GuiCommand::OpenMediaItem(m),
        GuiCommand::LoadSharedMedia {
            chat_id,
            filter,
            from_message_id,
        } => shared::GuiCommand::LoadSharedMedia {
            chat_id,
            filter,
            from_message_id,
        },
        GuiCommand::SaveMedia(id) => shared::GuiCommand::SaveMedia(id),
        GuiCommand::OpenUrl(url) => shared::GuiCommand::OpenUrl(url),
        GuiCommand::DecodePreview { file_id, path } => {
            shared::GuiCommand::EnsureFileDownloaded { file_id, path }
        }
        GuiCommand::SearchMessages(q) => shared::GuiCommand::SearchMessages(q),
        GuiCommand::SearchGlobalMessages(q) => shared::GuiCommand::SearchGlobalMessages(q),
        GuiCommand::JumpNextUnreadMention(id) => shared::GuiCommand::JumpNextUnreadMention(id),
        GuiCommand::LoadPinnedMessages(id) => shared::GuiCommand::LoadPinnedMessages(id),
        GuiCommand::LoadTopics(id) => shared::GuiCommand::LoadTopics(id),
        GuiCommand::LoadStickerSets => shared::GuiCommand::LoadStickerSets,
        GuiCommand::LoadStickerSet(id) => shared::GuiCommand::LoadStickerSet(id),
        GuiCommand::SendSticker { chat_id, sticker } => {
            shared::GuiCommand::SendSticker { chat_id, sticker }
        }
        GuiCommand::SetChatMuted(id, _muted) => shared::GuiCommand::ToggleMute(id),
        GuiCommand::SetChatPinned(id, _pinned) => shared::GuiCommand::TogglePinChat(id),
        GuiCommand::MovePinnedChat { chat_id, up } => {
            shared::GuiCommand::MovePinnedChat { chat_id, up }
        }
        GuiCommand::SetChatArchived(id, _archived) => shared::GuiCommand::ToggleArchive(id),
        GuiCommand::SetChatRead(id, _read) => shared::GuiCommand::ToggleRead(id),
        GuiCommand::ClearChatHistory(chat_id) => shared::GuiCommand::ClearHistory {
            chat_id,
            for_everyone: false,
        },
        GuiCommand::LeaveChat(id) | GuiCommand::DeleteChat(id) => shared::GuiCommand::LeaveChat(id),
        GuiCommand::SetChatBlocked(id, _blocked) => shared::GuiCommand::ToggleBlock(id),
        GuiCommand::FindPublicChat(u) => shared::GuiCommand::FindUsername(u),
        GuiCommand::LoadProfile(id) => shared::GuiCommand::LoadProfile(id),
        GuiCommand::ChangeProfile(c) => shared::GuiCommand::SaveProfile(c),
        GuiCommand::LoadSessions => shared::GuiCommand::LoadSessions,
        GuiCommand::TerminateSession(id) => shared::GuiCommand::TerminateSession(id),
        GuiCommand::TerminateOtherSessions => shared::GuiCommand::TerminateAllOtherSessions,
        GuiCommand::LoadStorage => shared::GuiCommand::LoadStorage,
        GuiCommand::ClearCache(c) => shared::GuiCommand::ClearCache(c),
        GuiCommand::PauseDownload(id) => shared::GuiCommand::ToggleTransfer(id),
        GuiCommand::CancelDownload(id) => shared::GuiCommand::CancelTransfer(id),
        GuiCommand::LoadBlocked => shared::GuiCommand::LoadBlocked,
        GuiCommand::UnblockSender(b) => shared::GuiCommand::UnblockSender(b.sender),
        GuiCommand::LoadPrivacy => shared::GuiCommand::LoadPrivacy,
        GuiCommand::SetShowReadDate(v) => shared::GuiCommand::SetShowReadDate(v),
        GuiCommand::SetPrivacyRules(s, r) => shared::GuiCommand::SetPrivacyRules(s, r),
        GuiCommand::LoadNotificationSettings(id) => {
            shared::GuiCommand::LoadNotificationSettings(id)
        }
        GuiCommand::SetNotificationOption(t, o, v) => {
            shared::GuiCommand::SetNotificationOption(t, o, v)
        }
        GuiCommand::ReportChat {
            chat_id,
            message_ids,
            reason,
        } => shared::GuiCommand::Report {
            chat_id,
            message_id: message_ids.into_iter().next(),
            comment: reason,
        },
        GuiCommand::SaveDraft { chat_id, text } => shared::GuiCommand::SaveDraft { chat_id, text },
        GuiCommand::QueryInlineBot {
            chat_id,
            bot_username,
            query,
            offset,
        } => shared::GuiCommand::QueryInlineBot {
            chat_id,
            bot_username,
            query,
            offset,
        },
        GuiCommand::SendInlineResult {
            chat_id,
            query_id,
            result_id,
            reply_to,
            silent,
        } => shared::GuiCommand::SendInlineResult {
            chat_id,
            query_id,
            result_id,
            reply_to,
            silent,
        },
        GuiCommand::DecodeMinithumbnail { .. }
        | GuiCommand::ClearFinishedDownloads
        | GuiCommand::ConfirmSession(_) => return None,
    })
}

fn render_qr_svg(code: &QrCode) -> String {
    use std::fmt::Write as _;

    let width = code.width();
    let quiet = 4usize;
    let total = width + quiet * 2;
    let mut path = String::with_capacity(width * width * 8);
    for (idx, color) in code.to_colors().into_iter().enumerate() {
        if color == QrColor::Dark {
            let x = (idx % width) + quiet;
            let y = (idx / width) + quiet;
            let _ = write!(path, "M{x} {y}h1v1h-1z");
        }
    }
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {total} {total}" shape-rendering="crispEdges"><rect width="{total}" height="{total}" fill="#FFFFFF"/><path d="{path}" fill="#0E1621"/></svg>"##
    )
}

#[cfg(feature = "media-preview")]
fn rgba_to_brush(rgba: image::RgbaImage) -> ImageBrush {
    let (w, h) = rgba.dimensions();
    ImageBrush::new(ImageData {
        data: Blob::from(rgba.into_raw()),
        format: ImageFormat::Rgba8,
        alpha_type: xilem::peniko::ImageAlphaType::Alpha,
        width: w,
        height: h,
    })
}

#[cfg(feature = "media-preview")]
fn decode_image_frames(path: &Path) -> Option<Vec<ImageBrush>> {
    use image::AnimationDecoder;
    use std::{fs::File, io::BufReader};

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if ext == "gif"
        && let Ok(file) = File::open(path)
        && let Ok(decoder) = image::codecs::gif::GifDecoder::new(BufReader::new(file))
    {
        let mut frames = Vec::new();
        for frame in decoder.into_frames().take(24).flatten() {
            let dyn_img = image::DynamicImage::ImageRgba8(frame.into_buffer());
            frames.push(rgba_to_brush(dyn_img.thumbnail(200, 200).to_rgba8()));
        }
        if !frames.is_empty() {
            return Some(frames);
        }
    }
    if ext == "webp"
        && let Ok(file) = File::open(path)
        && let Ok(decoder) = image::codecs::webp::WebPDecoder::new(BufReader::new(file))
        && decoder.has_animation()
    {
        let mut frames = Vec::new();
        for frame in decoder.into_frames().take(24).flatten() {
            let dyn_img = image::DynamicImage::ImageRgba8(frame.into_buffer());
            frames.push(rgba_to_brush(dyn_img.thumbnail(200, 200).to_rgba8()));
        }
        if !frames.is_empty() {
            return Some(frames);
        }
    }

    let img = image::open(path).ok()?;
    let resized = img.thumbnail(320, 320);
    Some(vec![rgba_to_brush(resized.to_rgba8())])
}

#[cfg(feature = "media-preview")]
fn decode_minithumbnail(b64: &str) -> Option<ImageBrush> {
    let bytes = decode_base64(b64)?;
    let img = image::load_from_memory(&bytes).ok()?;
    Some(rgba_to_brush(img.to_rgba8()))
}

#[cfg(feature = "media-preview")]
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}
