use std::str::FromStr;

use crossterm::event::{KeyCode, KeyModifiers};
use tgrs_app::session::{
    Action as SessionAction, Input, MessageOp, Open, timeline::TimelineScroll,
};
use tgrs_core::model::ChatCommand;

use crate::{app::error::AppError, settings::look::Restyled, ui::component_name::ComponentName};

/// Something to do with one chat message, from a chat key or the message actions menu.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum MessageCommand {
    /// Copy the message's text.
    Copy,
    /// Add or remove a reaction, picked from the reactions the chat allows.
    React,
    /// Reply to the message.
    Reply,
    /// Delete the message for everyone.
    DeleteForEveryone,
    /// Edit the message.
    Edit,
    /// Edit the message in the external editor (`app.editor`, `$EDITOR`).
    EditInEditor,
    /// Open a link in the message, picked when there are several.
    OpenLink,
    /// Open the attached media with the default application.
    OpenMedia,
    /// Save the attached media to the download directory.
    DownloadMedia,
    /// Select the message this one replies to.
    GoToReply,
    /// Pin the message, or unpin it if it's pinned.
    TogglePin,
    /// Copy the message's link (supergroups and channels).
    CopyLink,
    /// Delete the message for yourself only.
    DeleteForMe,
    /// Report the message to Telegram's moderators.
    Report,
    /// Forward the message to another chat.
    Forward,
    /// Reveal or hide spoilers in the message.
    ToggleSpoiler,
}

impl MessageCommand {
    /// What it does to the message; `None` for what only a terminal does.
    pub fn op(self) -> Option<MessageOp> {
        Some(match self {
            Self::Copy => MessageOp::Copy,
            Self::React => MessageOp::LoadReactions,
            Self::Reply => MessageOp::Reply,
            Self::DeleteForEveryone => MessageOp::Delete(true),
            Self::Edit => MessageOp::Edit,
            Self::EditInEditor => return None,
            Self::OpenLink => MessageOp::OpenLink,
            Self::OpenMedia => MessageOp::OpenMedia,
            Self::DownloadMedia => MessageOp::SaveMedia,
            Self::GoToReply => MessageOp::GoToReply,
            Self::TogglePin => MessageOp::TogglePin,
            Self::CopyLink => MessageOp::CopyLink,
            Self::DeleteForMe => MessageOp::Delete(false),
            Self::Report => MessageOp::Report,
            Self::Forward => MessageOp::Forward,
            Self::ToggleSpoiler => MessageOp::ToggleSpoiler,
        })
    }
}

/// What a key does in a popup over the shared session: an overlay or a menu.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum PopupOp {
    /// Close it.
    Close,
    /// Highlight the next entry.
    Next,
    /// Highlight the previous entry.
    Previous,
    /// Run the highlighted entry, or submit the text.
    Confirm,
    /// Do what the highlighted entry offers besides, the first being 0.
    Side(usize),
    /// Do what is done to the whole list.
    Bulk,
    /// Show the next tab, or edit the next field.
    NextTab,
    /// Show the previous tab, or edit the previous field.
    PreviousTab,
}

/// A chat preview image to download (when `path` is not on disk) and decode.
#[cfg(feature = "media-preview")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewRequest {
    /// The message the image belongs to.
    pub message_id: i64,
    /// TDLib's id of the image file.
    pub file_id: i32,
    /// Where it is on disk, if downloaded.
    pub path: Option<String>,
}

/// Payload for [`Action::PreviewDecoded`]: the request and its decode result.
/// [`Eq`] compares the request and error message only (Ok images are not compared).
#[cfg(feature = "media-preview")]
#[derive(Debug, Clone)]
pub struct PreviewDecodedPayload {
    /// What was decoded.
    pub request: PreviewRequest,
    /// The image, or why it couldn't be decoded.
    pub result: Result<image::DynamicImage, String>,
}

#[cfg(feature = "media-preview")]
impl PartialEq for PreviewDecodedPayload {
    fn eq(&self, other: &Self) -> bool {
        self.request == other.request
            && match (&self.result, &other.result) {
                (Ok(_), Ok(_)) => true,
                (Err(a), Err(b)) => a == b,
                _ => false,
            }
    }
}

#[cfg(feature = "media-preview")]
impl Eq for PreviewDecodedPayload {}

#[derive(Debug, Clone, Eq, PartialEq)]
/// `Modifiers` is a struct that represents the modifiers of a key event.
/// It is used to determine the state of the modifiers when a key event is
/// generated.
pub struct Modifiers {
    /// A boolean that represents the shift modifier.
    pub shift: bool,
    /// A boolean that represents the control modifier.
    pub control: bool,
    /// A boolean that represents the alt modifier.
    pub alt: bool,
    /// A boolean that represents the super modifier.
    pub super_: bool,
    /// A boolean that represents the hyper modifier.
    pub hyper: bool,
    /// A boolean that represents the meta modifier.
    pub meta: bool,
}
/// Implement the `From` trait for `KeyModifiers`
impl From<KeyModifiers> for Modifiers {
    fn from(modifiers: KeyModifiers) -> Self {
        Modifiers {
            shift: modifiers.contains(KeyModifiers::SHIFT),
            control: modifiers.contains(KeyModifiers::CONTROL),
            alt: modifiers.contains(KeyModifiers::ALT),
            super_: modifiers.contains(KeyModifiers::SUPER),
            hyper: modifiers.contains(KeyModifiers::HYPER),
            meta: modifiers.contains(KeyModifiers::META),
        }
    }
}
/// Implement the `From` trait for `Modifiers`
impl From<Modifiers> for KeyModifiers {
    fn from(modifiers: Modifiers) -> Self {
        let mut key_modifiers = KeyModifiers::empty();
        if modifiers.shift {
            key_modifiers.insert(KeyModifiers::SHIFT);
        }
        if modifiers.control {
            key_modifiers.insert(KeyModifiers::CONTROL);
        }
        if modifiers.alt {
            key_modifiers.insert(KeyModifiers::ALT);
        }
        if modifiers.super_ {
            key_modifiers.insert(KeyModifiers::SUPER);
        }
        if modifiers.hyper {
            key_modifiers.insert(KeyModifiers::HYPER);
        }
        if modifiers.meta {
            key_modifiers.insert(KeyModifiers::META);
        }
        key_modifiers
    }
}

/// What the keys, the mouse and the session ask the run loop and the UI to do. What is
/// done to chats and messages is the shared session's: [`Action::Session`].
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// A key that does nothing.
    Unknown,
    /// Quit the application.
    Quit,
    /// Quit, unless the prompt is focused.
    TryQuit,
    /// Draw the screen again.
    Render,
    /// The terminal's size changed.
    Resize(u16, u16),
    /// Text was pasted.
    Paste(String),
    /// The terminal lost the focus.
    FocusLost,
    /// The terminal has the focus again.
    FocusGained,
    /// A key pressed, not bound to anything.
    Key(KeyCode, Modifiers),

    /// Something for the shared session.
    Session(SessionAction),
    /// The session changed.
    SessionChanged,
    /// `theme.toml` was saved.
    Restyle(Box<Restyled>),
    /// The session set a text box's text.
    SetInput(Input, String),
    /// The session moved in the chat.
    Scroll(TimelineScroll),

    /// Focus a pane.
    FocusComponent(ComponentName),
    /// Focus a pane, once the open popup closes if there is one.
    FocusUnderPopup(ComponentName),
    /// Close the popup, or leave the prompt.
    UnfocusComponent,
    /// Focus the pane to the right: chat list, chat, then prompt.
    FocusNextPane,
    /// Focus the pane to the left.
    FocusPreviousPane,
    /// Make the focused pane wider.
    ResizePaneWider,
    /// Make the focused pane narrower.
    ResizePaneNarrower,
    /// Make the focused pane taller (the chat or the prompt).
    ResizePaneTaller,
    /// Make the focused pane shorter.
    ResizePaneShorter,
    /// Show or hide the chat list.
    ToggleChatList,
    /// Show or hide the archived chats.
    ToggleArchiveList,
    /// Hide the archived chats.
    CloseArchiveList,
    /// Show or hide the topic list.
    ToggleTopicList,
    /// Make the chat list wider.
    IncreaseChatListSize,
    /// Make the chat list narrower.
    DecreaseChatListSize,
    /// Make the prompt taller.
    IncreasePromptSize,
    /// Make the prompt shorter.
    DecreasePromptSize,

    /// Select the next chat.
    ChatListNext,
    /// Select the previous chat.
    ChatListPrevious,
    /// Select no chat, or stop searching.
    ChatListUnselect,
    /// Open the selected chat.
    ChatListOpen,
    /// Search the chat list.
    ChatListSearch,
    /// Show every chat again.
    ChatListRestoreSort,
    /// Select the next archived chat.
    ArchiveListNext,
    /// Select the previous archived chat.
    ArchiveListPrevious,
    /// Open the selected archived chat.
    ArchiveListOpen,
    /// Select the next topic.
    TopicListNext,
    /// Select the previous topic.
    TopicListPrevious,
    /// Open the selected topic.
    TopicListOpen,

    /// Select the message above.
    ChatWindowNext,
    /// Select the message below.
    ChatWindowPrevious,
    /// Select no message.
    ChatWindowUnselect,
    /// Do something to the selected message, or to the marked ones.
    SelectedMessage(MessageCommand),
    /// Edit a message in the external editor.
    EditInEditor(i64),
    /// Open the menu of the selected message.
    ShowMessageActions,
    /// Do something to the selected chat, or to the open one.
    SelectedChat(ChatCommand),
    /// Open the menu of the selected chat, or of the open one.
    ShowChatActions,
    /// Move the selected pinned chat up (`true`) or down.
    MovePinnedChat(bool),
    /// Show the profile of the selected chat, or of the open one.
    ShowProfile,
    /// Show your own profile.
    ShowMyProfile,
    /// Edit your own profile.
    ShowEditProfile,
    /// Show the notification settings, the open chat's first.
    ShowNotificationSettings,

    /// A key of the open popup.
    Popup(PopupOp),
    /// The files weren't sent after all.
    FilesNotSent,
    /// Open the leader menu (Space), listing the `[leader_menu]` keys.
    ShowLeaderMenu,
    /// Close the leader menu.
    HideLeaderMenu,
    /// Run the entry highlighted in the leader menu.
    LeaderMenuConfirm,
    /// Highlight the previous entry in the leader menu.
    LeaderMenuPrevious,
    /// Highlight the next entry in the leader menu.
    LeaderMenuNext,
    /// Show every key and what it does.
    ShowCommandGuide,
    /// Close the command guide.
    HideCommandGuide,

    /// Open the emoji, sticker and GIF picker.
    ShowStickerPicker,
    /// Move the picker's selection left.
    StickerPickerLeft,
    /// Move the picker's selection right.
    StickerPickerRight,
    /// Move the picker's selection up a row.
    StickerPickerUp,
    /// Move the picker's selection down a row.
    StickerPickerDown,
    /// Show the next sticker set.
    StickerPickerNextSet,
    /// Show the previous sticker set.
    StickerPickerPreviousSet,
    /// Switch between emoji, stickers and GIFs.
    StickerPickerNextTab,
    /// Send the selected sticker, or insert the emoji.
    StickerPickerSend,
    /// Download and decode a preview image off the main thread.
    #[cfg(feature = "media-preview")]
    LoadPreview(PreviewRequest),
    /// A preview image was decoded in the background.
    #[cfg(feature = "media-preview")]
    PreviewDecoded(PreviewDecodedPayload),

    /// A short message to show in the status bar.
    StatusMessage(String),
    /// The same for what went wrong: a hidden status bar shows it too.
    ErrorMessage(String),
    /// Send what the prompt holds.
    PromptSendMessage,
    /// Copy the selected text of the prompt.
    PromptCopy,
    /// Write the prompt's text in the external editor.
    PromptOpenEditor,
    /// Suspend the TUI to edit this text in the external editor.
    OpenEditor(String),
    /// The external editor closed: the edited text, or why there's none.
    EditorClosed(Result<String, String>),
    /// Pick files to send, in the desktop's file dialog or the built-in explorer.
    ShowFileUploadExplorer,
    /// Close the built-in file explorer.
    HideFileUploadExplorer,
    /// Activate the channel's official sponsored message CTA link.
    OpenSponsoredMessage,
    /// Show disclosure details for the channel's official sponsored message.
    ShowSponsoredInfo,
}
/// Implement the `Action` enum.
impl Action {
    /// Create an action from a key event.
    ///
    /// # Arguments
    /// * `key` - A `KeyCode` that represents the key code.
    /// * `modifiers` - A `KeyModifiers` struct that represents the modifiers.
    ///
    /// # Returns
    /// * `Action` - An action.
    pub fn from_key_event(key: KeyCode, modifiers: KeyModifiers) -> Self {
        Action::Key(key, Modifiers::from(modifiers))
    }
}

/// Implement the `FromStr` trait for `Action`.
impl FromStr for Action {
    type Err = AppError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let session = |action| Ok(Action::Session(action));
        let open = |open| Ok(Action::Session(SessionAction::Open(open)));
        if let Some(op) = popup_op(s) {
            return Ok(Action::Popup(op));
        }
        match s {
            "quit" => Ok(Action::Quit),
            "try_quit" => Ok(Action::TryQuit),
            "render" => Ok(Action::Render),
            "focus_chat_list" => Ok(Action::FocusComponent(ComponentName::ChatList)),
            "focus_archive_list" => Ok(Action::FocusComponent(ComponentName::ArchiveList)),
            "focus_topic_list" => Ok(Action::FocusComponent(ComponentName::TopicList)),
            "focus_chat" => Ok(Action::FocusComponent(ComponentName::Chat)),
            "focus_prompt" => Ok(Action::FocusComponent(ComponentName::Prompt)),
            "unfocus_component" => Ok(Action::UnfocusComponent),
            "focus_next_pane" => Ok(Action::FocusNextPane),
            "focus_previous_pane" => Ok(Action::FocusPreviousPane),
            "resize_pane_wider" => Ok(Action::ResizePaneWider),
            "resize_pane_narrower" => Ok(Action::ResizePaneNarrower),
            "resize_pane_taller" => Ok(Action::ResizePaneTaller),
            "resize_pane_shorter" => Ok(Action::ResizePaneShorter),
            "toggle_chat_list" => Ok(Action::ToggleChatList),
            "toggle_archive_list" => Ok(Action::ToggleArchiveList),
            "toggle_topic_list" => Ok(Action::ToggleTopicList),
            "increase_chat_list_size" => Ok(Action::IncreaseChatListSize),
            "decrease_chat_list_size" => Ok(Action::DecreaseChatListSize),
            "increase_prompt_size" => Ok(Action::IncreasePromptSize),
            "decrease_prompt_size" => Ok(Action::DecreasePromptSize),

            "chat_list_next" => Ok(Action::ChatListNext),
            "chat_list_previous" => Ok(Action::ChatListPrevious),
            "chat_list_unselect" => Ok(Action::ChatListUnselect),
            "chat_list_open" => Ok(Action::ChatListOpen),
            "chat_list_search" => Ok(Action::ChatListSearch),
            "chat_list_restore_sort" => Ok(Action::ChatListRestoreSort),
            "archive_list_next" => Ok(Action::ArchiveListNext),
            "archive_list_previous" => Ok(Action::ArchiveListPrevious),
            "archive_list_open" => Ok(Action::ArchiveListOpen),
            "topic_list_next" => Ok(Action::TopicListNext),
            "topic_list_previous" => Ok(Action::TopicListPrevious),
            "topic_list_open" => Ok(Action::TopicListOpen),
            "next_folder" => session(SessionAction::StepFolder(1)),
            "previous_folder" => session(SessionAction::StepFolder(-1)),

            "show_chat_actions" => Ok(Action::ShowChatActions),
            "move_chat_up" => Ok(Action::MovePinnedChat(true)),
            "move_chat_down" => Ok(Action::MovePinnedChat(false)),
            "toggle_chat_block" => Ok(Action::SelectedChat(ChatCommand::ToggleBlock)),
            "report_chat" => Ok(Action::SelectedChat(ChatCommand::Report)),
            "toggle_chat_mute" => Ok(Action::SelectedChat(ChatCommand::ToggleMute)),
            "toggle_chat_archive" => Ok(Action::SelectedChat(ChatCommand::ToggleArchive)),
            "toggle_chat_pin" => Ok(Action::SelectedChat(ChatCommand::TogglePin)),
            "toggle_chat_read" => Ok(Action::SelectedChat(ChatCommand::ToggleRead)),
            "leave_chat" => Ok(Action::SelectedChat(ChatCommand::Remove)),
            "clear_chat_history" => Ok(Action::SelectedChat(ChatCommand::ClearHistory)),
            "clear_chat_history_for_everyone" => {
                Ok(Action::SelectedChat(ChatCommand::ClearHistoryForEveryone))
            }
            "show_profile" => Ok(Action::ShowProfile),
            "show_my_profile" => Ok(Action::ShowMyProfile),
            "show_edit_profile" => Ok(Action::ShowEditProfile),
            "show_notification_settings" => Ok(Action::ShowNotificationSettings),
            "show_find_chat" => open(Open::FindChat),
            "show_blocked_list" => open(Open::BlockedList),
            "show_downloads" => open(Open::Downloads),
            "show_privacy" => open(Open::Privacy),
            "show_storage" => open(Open::Storage),
            "show_sessions" => open(Open::Sessions),
            "show_global_search" => open(Open::GlobalSearch),
            "open_saved_messages" => session(SessionAction::OpenSavedMessages),

            "chat_window_next" => Ok(Action::ChatWindowNext),
            "chat_window_previous" => Ok(Action::ChatWindowPrevious),
            "chat_window_unselect" => Ok(Action::ChatWindowUnselect),
            "chat_window_search" | "show_search_overlay" => open(Open::SearchMessages),
            "chat_window_restore_sort" => session(SessionAction::ScrollDownOrReturn(false)),
            "jump_to_next_mention" => session(SessionAction::JumpNextMention),
            "jump_to_next_reaction" => session(SessionAction::JumpNextUnreadReaction),
            "load_pinned_messages" | "toggle_chat_pinned_bar" | "show_pinned_messages_popup" => {
                open(Open::PinnedMessages)
            }
            "show_message_actions" => Ok(Action::ShowMessageActions),
            "chat_window_delete_for_everyone" => {
                Ok(Action::SelectedMessage(MessageCommand::DeleteForEveryone))
            }
            "chat_window_delete_for_me" => Ok(Action::SelectedMessage(MessageCommand::DeleteForMe)),
            "chat_window_copy" => Ok(Action::SelectedMessage(MessageCommand::Copy)),
            "chat_window_edit" => Ok(Action::SelectedMessage(MessageCommand::Edit)),
            "chat_window_edit_in_editor" => {
                Ok(Action::SelectedMessage(MessageCommand::EditInEditor))
            }
            "chat_window_reply" => Ok(Action::SelectedMessage(MessageCommand::Reply)),
            "react_message" => Ok(Action::SelectedMessage(MessageCommand::React)),
            "open_message_url" => Ok(Action::SelectedMessage(MessageCommand::OpenLink)),
            "go_to_replied_message" => Ok(Action::SelectedMessage(MessageCommand::GoToReply)),
            "toggle_message_pin" => Ok(Action::SelectedMessage(MessageCommand::TogglePin)),
            "copy_message_link" => Ok(Action::SelectedMessage(MessageCommand::CopyLink)),
            "open_message_media" => Ok(Action::SelectedMessage(MessageCommand::OpenMedia)),
            "download_message_media" => Ok(Action::SelectedMessage(MessageCommand::DownloadMedia)),
            "report_message" => Ok(Action::SelectedMessage(MessageCommand::Report)),
            "forward_message" => Ok(Action::SelectedMessage(MessageCommand::Forward)),
            "toggle_message_spoiler" => Ok(Action::SelectedMessage(MessageCommand::ToggleSpoiler)),
            "open_sponsored_message" => Ok(Action::OpenSponsoredMessage),
            "show_sponsored_info" => Ok(Action::ShowSponsoredInfo),

            "send_as_photos" => session(SessionAction::SendFilesAs(true)),
            "send_as_files" => session(SessionAction::SendFilesAs(false)),
            "show_leader_menu" => Ok(Action::ShowLeaderMenu),
            "hide_leader_menu" => Ok(Action::HideLeaderMenu),
            "leader_menu_confirm" => Ok(Action::LeaderMenuConfirm),
            "leader_menu_previous" => Ok(Action::LeaderMenuPrevious),
            "leader_menu_next" => Ok(Action::LeaderMenuNext),
            "show_command_guide" => Ok(Action::ShowCommandGuide),
            "hide_command_guide" => Ok(Action::HideCommandGuide),
            "show_sticker_picker" => Ok(Action::ShowStickerPicker),
            "sticker_picker_left" => Ok(Action::StickerPickerLeft),
            "sticker_picker_right" => Ok(Action::StickerPickerRight),
            "sticker_picker_up" => Ok(Action::StickerPickerUp),
            "sticker_picker_down" => Ok(Action::StickerPickerDown),
            "sticker_picker_next_set" => Ok(Action::StickerPickerNextSet),
            "sticker_picker_previous_set" => Ok(Action::StickerPickerPreviousSet),
            "sticker_picker_next_tab" => Ok(Action::StickerPickerNextTab),
            "sticker_picker_send" => Ok(Action::StickerPickerSend),

            "prompt_send_message" => Ok(Action::PromptSendMessage),
            "prompt_copy" => Ok(Action::PromptCopy),
            "prompt_paste_image" => session(SessionAction::PasteAttachment),
            "prompt_toggle_silent" => session(SessionAction::ToggleSilent),
            "prompt_open_editor" => Ok(Action::PromptOpenEditor),
            "show_file_upload_explorer" => Ok(Action::ShowFileUploadExplorer),
            "hide_file_upload_explorer" => Ok(Action::HideFileUploadExplorer),
            _ => Err(AppError::InvalidAction(s.to_string())),
        }
    }
}

/// The popup key a command names. Each popup's commands have their own names, so that
/// `keymap.toml` says what a key does there.
fn popup_op(command: &str) -> Option<PopupOp> {
    Some(match command {
        "popup_close"
        | "hide_picker"
        | "hide_sticker_picker"
        | "hide_chat_actions"
        | "hide_message_actions"
        | "hide_forward"
        | "hide_report"
        | "hide_blocked_list"
        | "hide_find_chat"
        | "hide_profile"
        | "hide_edit_profile"
        | "hide_downloads"
        | "hide_notification_settings"
        | "hide_privacy"
        | "hide_storage"
        | "hide_sessions"
        | "hide_pinned_messages_popup"
        | "hide_send_as"
        | "close_search_overlay" => PopupOp::Close,
        "popup_next"
        | "picker_next"
        | "chat_actions_next"
        | "message_actions_next"
        | "forward_next"
        | "report_next"
        | "blocked_list_next"
        | "downloads_next"
        | "notification_settings_next"
        | "privacy_next"
        | "storage_next"
        | "sessions_next"
        | "pinned_popup_next"
        | "send_as_next"
        | "profile_scroll_down" => PopupOp::Next,
        "popup_previous"
        | "picker_previous"
        | "chat_actions_previous"
        | "message_actions_previous"
        | "forward_previous"
        | "report_previous"
        | "blocked_list_previous"
        | "downloads_previous"
        | "notification_settings_previous"
        | "privacy_previous"
        | "storage_previous"
        | "sessions_previous"
        | "pinned_popup_previous"
        | "send_as_previous"
        | "profile_scroll_up" => PopupOp::Previous,
        "popup_confirm"
        | "picker_confirm"
        | "chat_actions_confirm"
        | "message_actions_confirm"
        | "forward_confirm"
        | "report_confirm"
        | "blocked_list_unblock"
        | "find_chat_confirm"
        | "edit_profile_confirm"
        | "downloads_open"
        | "downloads_toggle_pause"
        | "notification_settings_toggle"
        | "privacy_cycle"
        | "storage_clear_chat"
        | "sessions_terminate"
        | "pinned_popup_confirm_jump"
        | "search_overlay_submit"
        | "search_overlay_confirm"
        | "send_as_confirm" => PopupOp::Confirm,
        "popup_side"
        | "downloads_cancel"
        | "privacy_always"
        | "sessions_confirm"
        | "pinned_popup_open_media" => PopupOp::Side(0),
        "privacy_never" => PopupOp::Side(1),
        "privacy_follow" => PopupOp::Side(2),
        "popup_bulk"
        | "forward_toggle_copy"
        | "downloads_clear_finished"
        | "storage_clear_all"
        | "sessions_terminate_others" => PopupOp::Bulk,
        "popup_next_tab" | "edit_profile_next_field" => PopupOp::NextTab,
        "popup_previous_tab" | "edit_profile_previous_field" => PopupOp::PreviousTab,
        _ => return None,
    })
}
