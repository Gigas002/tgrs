//! The colors, from the shared design tokens.

use xilem::Color;

/// Tokens of the colors of people, by their ID.
const PEERS: [&str; 8] = [
    "peer.1", "peer.2", "peer.3", "peer.4", "peer.5", "peer.6", "peer.7", "peer.8",
];

/// Those at the top of their pictures without a photo.
const PICTURES: [&str; 8] = [
    "avatar.1", "avatar.2", "avatar.3", "avatar.4", "avatar.5", "avatar.6", "avatar.7", "avatar.8",
];
/// Those at the bottom.
const PICTURE_ENDS: [&str; 8] = [
    "avatarEnd.1",
    "avatarEnd.2",
    "avatarEnd.3",
    "avatarEnd.4",
    "avatarEnd.5",
    "avatarEnd.6",
    "avatarEnd.7",
    "avatarEnd.8",
];

/// The colors of a person or a chat.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Peer {
    /// Of the name.
    name: Color,
    /// Of the picture without a photo, at its top and its bottom.
    picture: [Color; 2],
}

/// The colors of people and chats, which are gone through with their IDs.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Peers {
    of: [Peer; PEERS.len()],
    count: usize,
}

impl Peers {
    /// Those whose tokens have the numbers `order`, from 1.
    fn new(color: impl Fn(&str) -> u32, order: &[u8]) -> Self {
        let number = |at: usize| usize::from(order.get(at).copied().unwrap_or(1));
        let of = |at: usize| {
            let token = |tokens: [&'static str; PEERS.len()]| {
                let token = tokens.get(number(at).wrapping_sub(1));
                rgba(color(token.unwrap_or(&tokens[0])))
            };
            Peer {
                name: token(PEERS),
                picture: [token(PICTURES), token(PICTURE_ENDS)],
            }
        };
        Self {
            of: std::array::from_fn(of),
            count: order.len().clamp(1, PEERS.len()),
        }
    }

    fn of(&self, id: i64) -> Peer {
        let at = id.unsigned_abs() % self.count as u64;
        self.of[at as usize]
    }
}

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
            peers: Peers,
        }

        impl Palette {
            /// Takes every color from `color`, which knows them by token name as
            /// `0xRRGGBBAA`. `order` has the numbers of the tokens of people and chats, from
            /// 1, and is gone through with their IDs.
            pub fn new(color: impl Fn(&str) -> u32, order: &[u8]) -> Self {
                Self {
                    $($role: rgba(color($token)),)*
                    peers: Peers::new(color, order),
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
    /// The caret of a text box; its usual color if transparent.
    caret = "text.caret",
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
    /// The check marks of the last message.
    chat_sent = "chatList.sent",
    /// The mark of a pinned chat.
    chat_pin = "chatList.pin",
    /// Who wrote it, or what kind of media it is.
    chat_author = "chatList.author",
    /// The open chat's name.
    active_name = "chatList.activeName",
    /// Its last message, and who wrote it.
    active_text = "chatList.activeText",
    /// The time of that.
    active_date = "chatList.activeDate",
    /// Its check marks.
    active_sent = "chatList.activeSent",
    /// Its mark if it is pinned.
    active_pin = "chatList.activePin",
    /// The word before its draft.
    active_draft = "chatList.activeDraft",
    /// Behind its count of unread messages when it is muted.
    active_unread_muted = "chatList.activeUnreadMuted",
    /// The dot when its person is online.
    active_online = "chatList.activeOnline",
    /// Around that dot.
    active_ring = "chatList.activeRing",
    /// Behind the icon of the archive, as a row over the chats.
    archive = "avatar.archive",
    /// Behind the open folder.
    folder_active_bg = "folder.activeBg",
    /// Its icon.
    folder_active_icon = "folder.activeIcon",
    /// Behind a folder under the pointer; #00000000 for nothing.
    folder_hover = "folder.hoverBg",
    /// Behind the count of a folder.
    folder_badge = "folder.badge",
    /// Behind that of the open one.
    folder_badge_active = "folder.badgeActive",
    /// Behind that of one with muted chats only.
    folder_badge_muted = "folder.badgeMuted",
    /// The icons of the rail's buttons; #00000000 for that of other icon buttons.
    folder_button = "folder.button",
    /// The icon of a button under the pointer; clear for its usual color.
    icon_hover = "iconButton.hoverIcon",
    /// Behind such a button while what it opens is open.
    icon_active = "iconButton.activeBg",
    /// The wave a press makes in a button or a line.
    ripple = "ripple.plain",
    /// That in the main button of a page.
    button_ripple = "ripple.button",
    /// That in a button of a box.
    dialog_ripple = "ripple.dialog",
    /// That in one that destroys something.
    danger_ripple = "ripple.danger",
    /// That in an entry of a menu.
    menu_ripple = "ripple.menu",
    /// That in a chat of the list.
    chat_ripple = "ripple.chat",
    /// That in the open one.
    active_ripple = "ripple.activeChat",
    /// That in a folder.
    folder_ripple = "ripple.folder",
    /// That in a button of a bot under its message.
    bot_ripple = "ripple.botButton",
    /// That in a button to answer a bot with.
    answer_ripple = "ripple.answerButton",
    /// That in a round button over the messages.
    corner_ripple = "ripple.cornerButton",
    /// The bar at the top of a window with a frame of its own.
    title = "windowTitle.bg",
    /// That while another window is used.
    title_inactive = "windowTitle.inactiveBg",
    /// Its buttons.
    title_icon = "windowTitle.icon",
    /// One under the pointer.
    title_icon_hover = "windowTitle.hoverIcon",
    /// Behind it.
    title_hover = "windowTitle.hoverBg",
    /// That to close the window under the pointer.
    title_close_icon = "windowTitle.closeIcon",
    /// Behind it.
    title_close = "windowTitle.closeBg",
    /// The button that sends.
    send = "composer.send",
    /// What a message says in the line over the text being written, and in that of pinned ones.
    strip_text = "strip.text",
    /// The icons of their buttons; #00000000 for that of other icon buttons.
    strip_button = "strip.button",
    /// The bar at its left.
    pinned_bar = "pinned.bar",
    /// The icon of a reply or an edit in the first of them.
    strip_icon = "strip.icon",
    /// The strip of pinned messages.
    pinned_bg = "pinned.bg",
    /// A floating notice.
    toast = "toast.bg",
    /// Its text.
    toast_text = "toast.text",
    /// One that tells what went wrong.
    toast_error = "toast.errorBg",
    /// Its text.
    toast_error_text = "toast.errorText",
    /// Around a notice.
    toast_border = "toast.border",
    /// Behind it.
    toast_shadow = "toast.shadow",
    /// Days between messages.
    service_color = "service.text",
    /// Its text.
    unread_bar_color = "unreadBar.text",
    /// Behind it.
    unread_bar_bg = "unreadBar.bg",
    /// The check marks after the time.
    message_sent = "message.sent",
    /// Links and mentions in an incoming message.
    link_in = "message.inLink",
    /// Who an incoming message is forwarded from, or replies to.
    from_in = "message.inFrom",
    /// Code in an incoming message; clear for the color of the text around it.
    code_in = "message.inCode",
    /// Links and mentions in an outgoing message.
    link_out = "message.outLink",
    /// Who an outgoing message is forwarded from, or replies to.
    from_out = "message.outFrom",
    /// Code in an outgoing message; clear for the color of the text around it.
    code_out = "message.outCode",
    /// What a message quotes.
    quote_color = "quote.text",
    /// Behind a reaction to an incoming message, as a pill.
    reaction_in = "reaction.inBg",
    /// How many chose it.
    reaction_in_text = "reaction.inText",
    /// Behind it if the user did.
    reaction_in_chosen = "reaction.inChosen",
    /// Behind a reaction to an outgoing message, as a pill.
    reaction_out = "reaction.outBg",
    /// How many chose that.
    reaction_out_text = "reaction.outText",
    /// Behind that if the user did.
    reaction_out_chosen = "reaction.outChosen",
    /// How many chose what the user did.
    reaction_chosen_text = "reaction.chosenText",
    /// A button of a bot under its message.
    bot_button = "botButton.bg",
    /// It under the pointer.
    bot_button_hover = "botButton.hoverBg",
    /// What it says.
    bot_button_text = "botButton.text",
    /// A button to answer a bot with.
    answer_button = "answerButton.bg",
    /// It under the pointer.
    answer_button_hover = "answerButton.hoverBg",
    /// What it says.
    answer_button_text = "answerButton.text",
    /// A round button over the messages under the pointer.
    corner_hover = "cornerButton.hoverBg",
    /// The line around it.
    corner_border = "cornerButton.border",
    /// What is on it.
    corner_icon = "cornerButton.icon",
    /// Behind the time on a picture and the button that plays a video.
    picture_time_bg = "picture.timeBg",
    /// That time and that button.
    picture_time = "picture.timeText",
    /// The circle of a file in an incoming message.
    file_in = "file.inBg",
    /// The same in an outgoing message.
    file_out = "file.outBg",
    /// The icon in such a circle.
    file_icon = "file.icon",
    /// What a press on an incoming document with a picture does.
    file_in_press = "file.inPress",
    /// The same of an outgoing one.
    file_out_press = "file.outPress",
    /// The waveform of an incoming voice message.
    file_in_wave = "file.inWave",
    /// That of an outgoing one.
    file_out_wave = "file.outWave",
    /// The icons in a menu; as the text if transparent.
    menu_icon = "menu.icon",
    /// The line around a box over the window.
    drawer_border = "drawer.border",
    /// A line of the main menu, of Settings or of a profile.
    option_text = "option.text",
    /// The icon before it.
    option_icon = "option.icon",
    /// What explains it.
    option_hint = "option.hint",
    /// What it is set to, at its right.
    option_value = "option.value",
    /// A switch that is on.
    option_on = "option.on",
    /// A switch that is off.
    option_off = "option.off",
    /// What is between two kinds of settings.
    option_divider = "option.divider",
    /// Behind the picture and the name of a profile in sections.
    profile_cover = "profile.cover",
    /// Its buttons there.
    profile_button = "profile.button",
    /// A selected message of someone else.
    selected_in = "selected.inBg",
    /// One of the user's own.
    selected_out = "selected.outBg",
    /// The text of a selected message, and what it quotes.
    selected_text = "selected.text",
    /// Its time and its check marks.
    selected_date = "selected.date",
    /// Links and mentions in it.
    selected_link = "selected.link",
    /// Who it is from, forwarded from or replies to.
    selected_from = "selected.from",
    /// Code in it.
    selected_code = "selected.code",
    /// The circle of a file in one of someone else.
    selected_file_in = "selected.inFile",
    /// The same in one of the user's own.
    selected_file_out = "selected.outFile",
    /// The waveform in it.
    selected_wave = "selected.wave",
    /// Behind a reaction to one of someone else, as a pill.
    selected_reaction_in = "selected.inReaction",
    /// Behind a reaction to one of the user's own.
    selected_reaction_out = "selected.outReaction",
    /// Over a picture in it.
    selected_picture = "selected.picture",
    /// Behind the time on such a picture.
    selected_picture_time = "selected.pictureTime",
    /// Behind the time of one without a bubble.
    selected_service = "selected.service",
    /// The circle at the right of the messages while some are selected.
    check_bg = "check.bg",
    /// It beside a selected one.
    check_on = "check.on",
    /// The line around it.
    check_line = "check.line",
    /// The mark in it.
    check_mark = "check.mark",
    /// How many messages are selected, on a button.
    selection_count = "selectionBar.count",
    /// Behind the reactions over a menu (`[menus] reactions`).
    reactions_bg = "reactionStrip.bg",
    /// Behind the arrow for more of them.
    reactions_more_bg = "reactionStrip.moreBg",
    /// That arrow.
    reactions_more = "reactionStrip.more",
    /// A button of a box under the pointer.
    dialog_hover = "dialog.buttonHover",
    /// One that destroys something.
    dialog_danger_hover = "dialog.dangerHover",
    /// Around what can be checked in a box.
    dialog_check = "dialog.check",
    /// Over a sticker in one without a bubble, where that is not transparent.
    selected_sticker = "selected.sticker",
}

impl Palette {
    /// These where they are in a selected message.
    pub(super) fn of_selected(self) -> Self {
        let p = self;
        Self {
            bubble_in: p.selected_in,
            bubble_out: p.selected_out,
            text_primary: p.selected_text,
            quote_color: p.selected_text,
            meta_in: p.selected_date,
            meta_out: p.selected_date,
            message_sent: p.selected_date,
            link_in: p.selected_link,
            link_out: p.selected_link,
            accent_text: p.selected_link,
            from_in: p.selected_from,
            from_out: p.selected_from,
            reply_bar_in: p.selected_from,
            reply_bar_out: p.selected_from,
            file_in_press: p.selected_from,
            file_out_press: p.selected_from,
            code_in: p.selected_code,
            code_out: p.selected_code,
            file_in: p.selected_file_in,
            file_out: p.selected_file_out,
            file_in_wave: p.selected_wave,
            file_out_wave: p.selected_wave,
            reaction_in: p.selected_reaction_in,
            reaction_in_text: p.selected_from,
            reaction_in_chosen: p.selected_file_in,
            reaction_out: p.selected_reaction_out,
            reaction_out_text: p.selected_from,
            reaction_out_chosen: p.selected_file_out,
            picture_time_bg: p.selected_picture_time,
            date_pill: p.selected_service,
            peers: Peers {
                of: p.peers.of.map(|peer| Peer {
                    name: p.selected_from,
                    ..peer
                }),
                ..p.peers
            },
            ..p
        }
    }

    /// The color of the name of the person or chat `id`.
    pub fn peer(&self, id: i64) -> Color {
        self.peers.of(id).name
    }

    /// The colors at the top and at the bottom of their picture without a photo.
    pub fn picture(&self, id: i64) -> [Color; 2] {
        self.peers.of(id).picture
    }
}
