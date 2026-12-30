//! The colors, from the shared design tokens.

use xilem::Color;

/// Tokens of the colors of people, by their ID.
const PEERS: [&str; 8] = [
    "peer.1", "peer.2", "peer.3", "peer.4", "peer.5", "peer.6", "peer.7", "peer.8",
];

fn rgba(color: u32) -> Color {
    let [r, g, b, a] = color.to_be_bytes();
    Color::from_rgba8(r, g, b, a)
}

macro_rules! palette {
    ($($(#[$doc:meta])* $role:ident = $token:literal,)*) => {
        /// The colors by what they are for.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Palette {
            $($(#[$doc])* pub $role: Color,)*
            peers: [Color; PEERS.len()],
        }

        impl Palette {
            /// Takes every color from `color`, which knows them by token name as
            /// `0xRRGGBBAA`.
            pub fn new(color: impl Fn(&str) -> u32) -> Self {
                Self {
                    $($role: rgba(color($token)),)*
                    peers: PEERS.map(|token| rgba(color(token))),
                }
            }
        }
    };
}

palette! {
    /// Chat canvas.
    bg = "surface.bg",
    /// Sidebar, header and composer.
    surface = "surface.window",
    /// A hovered row.
    surface_hover = "surface.hover",
    /// Inputs, panels and hovered icon buttons.
    surface_elevated = "surface.elevated",
    /// A hovered button on a panel.
    surface_elevated_hover = "surface.elevatedHover",
    /// The open chat.
    surface_selected = "surface.active",
    /// The open chat, hovered.
    surface_selected_hover = "surface.activeHover",
    /// Around a popover, and a control with a border but no color for it.
    popover_border = "surface.popoverBorder",
    /// Hairline between panes.
    border = "surface.border",
    /// Lines inside a panel.
    separator = "surface.separator",
    /// The buttons over the messages.
    to_down = "surface.toDown",
    /// Text.
    text_primary = "text.primary",
    /// Less important text, and icons.
    text_secondary = "text.secondary",
    /// What an empty text box is for.
    placeholder = "text.placeholder",
    /// Times in the chat list.
    text_date = "text.date",
    /// A folder's icon and name.
    folder = "text.sidebar",
    /// Those of the open folder.
    folder_active = "text.sidebarActive",
    /// Time in an incoming bubble.
    meta_in = "message.inDate",
    /// Time and checks in an outgoing bubble.
    meta_out = "message.outDate",
    /// Telegram's blue.
    accent = "accent.primary",
    /// The blue, hovered.
    accent_hover = "accent.primaryHover",
    /// The button for the main thing to do.
    button = "accent.button",
    /// That button, hovered.
    button_hover = "accent.buttonHover",
    /// Links, active tabs and the send icon.
    accent_text = "text.accent",
    /// Text on an accent or a picture.
    accent_fg = "text.onAccent",
    /// Incoming bubble.
    bubble_in = "message.inBg",
    /// Outgoing bubble.
    bubble_out = "message.outBg",
    /// Behind a selected message's row.
    selection_overlay = "message.selectionOverlay",
    /// Beside a quote in an incoming bubble.
    reply_bar_in = "message.inReplyBar",
    /// Beside a quote in an outgoing bubble.
    reply_bar_out = "message.outReplyBar",
    /// Behind a quote or link preview in a bubble.
    reply_bg = "message.replyBg",
    /// Behind code in a bubble.
    code_bg = "message.codeBg",
    /// Over a hidden spoiler.
    spoiler = "message.spoiler",
    /// Behind selected text.
    text_selection = "message.textSelection",
    /// Unread count.
    badge_unread = "accent.unread",
    /// Unread count of a muted chat.
    badge_muted = "accent.unreadMuted",
    /// Behind dates between messages.
    date_pill = "message.serviceBg",
    /// What destroys something, and errors.
    danger = "accent.danger",
    /// The word before a draft.
    draft = "accent.draft",
    /// Someone online.
    online = "accent.online",
    /// Behind the mark in the middle of a QR code, and the ring while there is none.
    qr_mark = "qr.mark",
    /// Over the window behind a box.
    dim = "surface.dim",
    /// The title of a step of signing in.
    sign_in_title = "signIn.title",
    /// What a step of signing in says.
    sign_in_text = "signIn.text",
    /// What went wrong while signing in.
    sign_in_error = "signIn.error",
    /// The top of the start page's cover.
    sign_in_cover_top = "signIn.coverTop",
    /// The bottom of it.
    sign_in_cover_bottom = "signIn.coverBottom",
    /// The clouds and icons on it.
    sign_in_cover_art = "signIn.coverArt",
    /// Behind a digit of a code.
    field_cell = "field.cell",
    /// Around one.
    field_cell_line = "field.cellLine",
    /// Around the one that is typed next.
    field_cell_active = "field.cellActive",
    /// Around those of a wrong code.
    field_error = "field.error",
    /// Under a field of a form.
    field_line = "field.line",
    /// Under the field that is typed in.
    field_line_active = "field.lineActive",
}

impl Palette {
    /// The color of the name and the picture of the person or chat `id`.
    pub fn peer(&self, id: i64) -> Color {
        self.peers[(id.unsigned_abs() % 8) as usize]
    }
}
