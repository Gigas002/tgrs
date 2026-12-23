use std::fmt::{Display, Formatter, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// `ComponentName` is an enum that represents the name of a component in the
/// user interface.
pub enum ComponentName {
    /// The core window.
    CoreWindow,
    /// The chat list.
    ChatList,
    /// The archived chats, right of the chat list.
    ArchiveList,
    /// The topics of the open forum chat, right of the chat list.
    TopicList,
    /// The chat.
    Chat,
    /// The prompt.
    Prompt,
    /// The reply message window.
    ReplyMessage,
    /// The title bar.
    TitleBar,
    /// The status bar.
    StatusBar,
    /// The command guide popup.
    CommandGuide,
    /// The search overlay (server-side chat message search).
    SearchOverlay,
    /// The actions menu of a chat message.
    MessageActions,
    /// The file upload explorer popup.
    FileUploadExplorer,
    /// Pinned messages browser popup (open chat).
    PinnedMessagesPopup,
    /// Popup to pick a reaction or a link.
    Picker,
    /// Popup to pick a sticker to send.
    StickerPicker,
    /// The actions menu of a chat.
    ChatActions,
    /// The profile of a chat.
    Profile,
    /// Asks for a username to open its chat.
    FindChat,
    /// Edits your own profile.
    EditProfile,
    /// Reports a chat or a message, step by step.
    Report,
    /// The people and chats you've blocked.
    BlockedList,
    /// Your active sessions.
    Sessions,
    /// Picks a chat to forward messages to.
    Forward,
    /// The downloads started from messages.
    Downloads,
    /// The disk space used, to clear the cache.
    Storage,
    /// Telegram's notification settings.
    NotificationSettings,
    /// Your privacy settings.
    Privacy,
    /// The leader menu (Space), like concord's.
    LeaderMenu,
    /// Asks whether images are sent as photos or as files.
    SendAs,
}

impl ComponentName {
    /// Every component, in a fixed order.
    pub const ALL: [Self; 30] = [
        Self::CoreWindow,
        Self::ChatList,
        Self::ArchiveList,
        Self::TopicList,
        Self::Chat,
        Self::Prompt,
        Self::ReplyMessage,
        Self::TitleBar,
        Self::StatusBar,
        Self::CommandGuide,
        Self::SearchOverlay,
        Self::MessageActions,
        Self::FileUploadExplorer,
        Self::PinnedMessagesPopup,
        Self::Picker,
        Self::StickerPicker,
        Self::ChatActions,
        Self::Profile,
        Self::FindChat,
        Self::EditProfile,
        Self::Report,
        Self::BlockedList,
        Self::Sessions,
        Self::Forward,
        Self::Downloads,
        Self::Storage,
        Self::NotificationSettings,
        Self::Privacy,
        Self::LeaderMenu,
        Self::SendAs,
    ];

    /// The popups (modal overlays); only one is shown at a time.
    pub const POPUPS: [Self; 21] = [
        Self::CommandGuide,
        Self::SearchOverlay,
        Self::MessageActions,
        Self::FileUploadExplorer,
        Self::PinnedMessagesPopup,
        Self::Picker,
        Self::StickerPicker,
        Self::ChatActions,
        Self::Profile,
        Self::FindChat,
        Self::EditProfile,
        Self::Report,
        Self::BlockedList,
        Self::Sessions,
        Self::Forward,
        Self::Downloads,
        Self::Storage,
        Self::NotificationSettings,
        Self::Privacy,
        Self::LeaderMenu,
        Self::SendAs,
    ];

    /// Whether the popup draws what is open in the shared session.
    pub fn is_session_popup(&self) -> bool {
        self.is_popup()
            && !matches!(
                self,
                Self::CommandGuide | Self::LeaderMenu | Self::FileUploadExplorer
            )
    }

    /// Returns true if this component is a popup (overlay) component.
    /// Popup components are modal overlays that should hide other popups when shown.
    pub fn is_popup(&self) -> bool {
        Self::POPUPS.contains(self)
    }
}

impl Display for ComponentName {
    fn fmt(&self, f: &mut Formatter) -> Result {
        match self {
            ComponentName::CoreWindow => write!(f, "Core Window"),
            ComponentName::ChatList => write!(f, "Chat List"),
            ComponentName::ArchiveList => write!(f, "Archive List"),
            ComponentName::TopicList => write!(f, "Topic List"),
            ComponentName::Chat => write!(f, "Chat"),
            ComponentName::Prompt => write!(f, "Prompt"),
            ComponentName::TitleBar => write!(f, "Title Bar"),
            ComponentName::StatusBar => write!(f, "Status Bar"),
            ComponentName::ReplyMessage => write!(f, "Reply Message"),
            ComponentName::CommandGuide => write!(f, "Command Guide"),
            ComponentName::SearchOverlay => write!(f, "Search Overlay"),
            ComponentName::MessageActions => write!(f, "Message Actions"),
            ComponentName::FileUploadExplorer => write!(f, "File Upload Explorer"),
            ComponentName::PinnedMessagesPopup => write!(f, "Pinned Messages"),
            ComponentName::Picker => write!(f, "Picker"),
            ComponentName::StickerPicker => write!(f, "Sticker Picker"),
            ComponentName::ChatActions => write!(f, "Chat Actions"),
            ComponentName::Profile => write!(f, "Profile"),
            ComponentName::FindChat => write!(f, "Find Chat"),
            ComponentName::EditProfile => write!(f, "Edit Profile"),
            ComponentName::Report => write!(f, "Report"),
            ComponentName::BlockedList => write!(f, "Blocked List"),
            ComponentName::Sessions => write!(f, "Sessions"),
            ComponentName::Forward => write!(f, "Forward"),
            ComponentName::Downloads => write!(f, "Downloads"),
            ComponentName::Storage => write!(f, "Storage"),
            ComponentName::NotificationSettings => write!(f, "Notification Settings"),
            ComponentName::Privacy => write!(f, "Privacy"),
            ComponentName::LeaderMenu => write!(f, "Leader Menu"),
            ComponentName::SendAs => write!(f, "Send As"),
        }
    }
}
