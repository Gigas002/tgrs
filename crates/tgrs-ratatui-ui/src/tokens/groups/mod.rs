//! The names the look is set by: the highlight groups (a style each) and the bordered
//! surfaces (a border shape each), with the names `theme.toml` gives them.

macro_rules! define_border_surfaces {
    ($($variant:ident => $name:literal, rounded_by_default = $rounded:literal),+ $(,)?) => {
        /// A kind of framed surface whose border shape is configurable.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        #[repr(usize)]
        pub enum BorderSurface {
            $(#[doc = concat!("`", $name, "` in `[ui.border]`.")] $variant),+
        }

        impl BorderSurface {
            /// Every surface.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            /// How many surfaces there are.
            pub const COUNT: usize = Self::ALL.len();

            /// The surface named `name` in `[ui.border]`.
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }

            /// Whether the surface is rounded unless the theme says otherwise.
            pub const fn rounded_by_default(self) -> bool {
                match self {
                    $(Self::$variant => $rounded),+
                }
            }
        }
    };
}

define_border_surfaces! {
    Pane => "pane", rounded_by_default = false,
    Composer => "composer", rounded_by_default = true,
    Modal => "modal", rounded_by_default = false,
    Picker => "picker", rounded_by_default = false,
    Message => "message", rounded_by_default = true,
}

macro_rules! define_highlight_groups {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        /// A named style used by the UI, like a Vim highlight group.
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        #[repr(usize)]
        pub enum HighlightGroup {
            $(#[doc = concat!("`[highlight.", $name, "]`.")] $variant),+
        }

        impl HighlightGroup {
            /// Every group.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            /// How many groups there are.
            pub const COUNT: usize = Self::ALL.len();

            /// The group's name in `theme.toml`.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),+
                }
            }

            /// The group named `name` in `theme.toml`.
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

define_highlight_groups! {
    Normal => "Normal",
    Strong => "Strong",
    Emphasis => "Emphasis",
    Muted => "Muted",
    Title => "Title",
    Heading => "Heading",
    Decoration => "Decoration",
    Hint => "Hint",
    Description => "Description",
    Shortcut => "Shortcut",
    ChatTypeMarker => "ChatTypeMarker",
    FieldLabel => "FieldLabel",
    SearchContext => "SearchContext",
    Timestamp => "Timestamp",
    Placeholder => "Placeholder",
    Disabled => "Disabled",
    Loading => "Loading",
    Edited => "Edited",
    Unavailable => "Unavailable",
    PaneTitle => "PaneTitle",
    ModalTitle => "ModalTitle",
    ComposerTitle => "ComposerTitle",
    HeaderTitle => "HeaderTitle",
    HeaderLabel => "HeaderLabel",
    MessageAuthor => "MessageAuthor",
    SelfMessageAuthor => "SelfMessageAuthor",
    MessageTimestamp => "MessageTimestamp",
    MessageSecondary => "MessageSecondary",
    ChatPreview => "ChatPreview",
    HeaderError => "HeaderError",
    HeaderWarning => "HeaderWarning",
    Border => "Border",
    FocusBorder => "FocusBorder",
    Selection => "Selection",
    SelectionBorder => "SelectionBorder",
    PaneBorder => "PaneBorder",
    FocusedPaneBorder => "FocusedPaneBorder",
    ComposerBorder => "ComposerBorder",
    ActiveComposerBorder => "ActiveComposerBorder",
    ModalBorder => "ModalBorder",
    ComposerPickerBorder => "ComposerPickerBorder",
    SelectedRow => "SelectedRow",
    SelectionMarker => "SelectionMarker",
    ActiveField => "ActiveField",
    ActiveTab => "ActiveTab",
    MessageSelectedBorder => "MessageSelectedBorder",
    ReplyTargetBorder => "ReplyTargetBorder",
    ScrollbarThumb => "ScrollbarThumb",
    ScrollbarTrack => "ScrollbarTrack",
    UnreadNotice => "UnreadNotice",
    Editing => "Editing",
    Reaction => "Reaction",
    SelfReaction => "SelfReaction",
    PresenceOnline => "PresenceOnline",
    PresenceOffline => "PresenceOffline",
    NavigationActive => "NavigationActive",
    NavigationMentioned => "NavigationMentioned",
    NavigationUnread => "NavigationUnread",
    MentionBadge => "MentionBadge",
    NotificationBadge => "NotificationBadge",
    MutedChat => "MutedChat",
    PinnedBadge => "PinnedBadge",
    MessageBody => "MessageBody",
    MarkdownQuote => "MarkdownQuote",
    MarkdownMarker => "MarkdownMarker",
    MessageAttachment => "MessageAttachment",
    InlineCode => "InlineCode",
    MessageLink => "MessageLink",
    MentionSelf => "MentionSelf",
    MentionOther => "MentionOther",
    UnreadDivider => "UnreadDivider",
    DateDivider => "DateDivider",
    BotBadge => "BotBadge",
    ReadReceipt => "ReadReceipt",
    Error => "Error",
    Warning => "Warning",
    Success => "Success",
    Info => "Info",
}

#[cfg(test)]
mod tests;
