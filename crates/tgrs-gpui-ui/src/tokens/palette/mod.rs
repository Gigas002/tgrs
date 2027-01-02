//! The colors, from the shared design tokens.

use std::cell::{Cell, RefCell};

use gpui::{Rgba, rgba};

/// No color.
pub fn clear() -> Rgba {
    rgba(0)
}

/// `color`, of which only the part `seen` is.
pub fn faded(color: Rgba, seen: f32) -> Rgba {
    Rgba {
        a: color.a * seen,
        ..color
    }
}

thread_local! {
    /// GPUI draws on one thread.
    static PALETTE: Cell<Option<Palette>> = const { Cell::new(None) };
    /// What is drawn now is in a selected message.
    static IN_SELECTED: Cell<bool> = const { Cell::new(false) };
}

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
#[derive(Clone, Copy)]
struct Peer {
    name: Rgba,
    picture: [Rgba; 2],
}

thread_local! {
    static PEER_COLORS: RefCell<Vec<Peer>> = const { RefCell::new(Vec::new()) };
}

macro_rules! palette {
    ($($(#[$doc:meta])* $role:ident = $token:literal,)*) => {
        #[derive(Clone, Copy)]
        struct Palette {
            $($role: Rgba,)*
        }

        /// The colors by what they are for.
        pub struct NightPalette;

        impl NightPalette {
            /// Takes every color from `color`, which knows them by token name as
            /// `0xRRGGBBAA`. Has to run before anything is drawn, on the same thread; what is
            /// drawn after another call has its colors.
            pub fn install(color: impl Fn(&str) -> u32) {
                PALETTE.set(Some(Palette {
                    $($role: rgba(color($token)),)*
                }));
            }

            $($(#[$doc])* pub fn $role() -> Rgba {
                palette().$role
            })*
        }
    };
}

palette! {
    /// Chat canvas.
    bg = "surface.bg",
    /// Sidebar, header and composer.
    surface = "surface.window",
    /// A hovered row or menu item.
    surface_hover = "surface.hover",
    /// Inputs, panels and hovered icon buttons.
    surface_elevated = "surface.elevated",
    /// Hovered, what is drawn on that.
    surface_elevated_hover = "surface.elevatedHover",
    /// The open chat.
    surface_selected = "surface.active",
    /// The open chat, hovered.
    surface_selected_hover = "surface.activeHover",
    /// Hairline between panes.
    border = "surface.border",
    /// Lines inside a panel or a menu.
    separator = "surface.separator",
    /// Over the window behind a box.
    dim = "surface.dim",
    /// Border of menus and popovers.
    popover_border = "surface.popoverBorder",
    /// Text.
    text_primary = "text.primary",
    /// Less important text, and icons.
    text_secondary = "text.secondary",
    /// In an empty text box.
    placeholder = "text.placeholder",
    /// The caret of a text box; its usual color if transparent.
    caret = "text.caret",
    /// Times in the chat list.
    text_date = "text.date",
    /// A folder's icon and name.
    folder = "text.sidebar",
    /// Those of the open folder.
    folder_active = "text.sidebarActive",
    /// Text on an accent or a picture.
    on_accent = "text.onAccent",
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
    /// Incoming bubble.
    bubble_in = "message.inBg",
    /// Outgoing bubble.
    bubble_out = "message.outBg",
    /// Over a selected message row.
    selection_overlay = "message.selectionOverlay",
    /// Unread count.
    badge_unread = "accent.unread",
    /// Unread count of a muted chat.
    badge_muted = "accent.unreadMuted",
    /// Behind dates between messages.
    date_pill = "message.serviceBg",
    /// Beside a quote in an incoming bubble.
    reply_bar_in = "message.inReplyBar",
    /// Beside a quote in an outgoing bubble.
    reply_bar_out = "message.outReplyBar",
    /// Behind a quote in a bubble.
    reply_bg = "message.replyBg",
    /// Behind code in a bubble.
    code_bg = "message.codeBg",
    /// Over a hidden spoiler.
    spoiler = "message.spoiler",
    /// What destroys something, and errors.
    danger = "accent.danger",
    /// The word before a draft.
    draft = "accent.draft",
    /// The round buttons over the messages.
    to_down = "surface.toDown",
    /// Someone online.
    online = "accent.online",
    /// Selected text.
    text_selection = "message.textSelection",
    /// Under a field of a form.
    field_line = "field.line",
    /// Under the field that is typed in.
    field_line_active = "field.lineActive",
    /// A cell for a digit of a code.
    field_cell = "field.cell",
    /// Around it.
    field_cell_line = "field.cellLine",
    /// Around the one that is typed in.
    field_cell_active = "field.cellActive",
    /// Around those of a wrong code.
    field_error = "field.error",
    /// Titles of the screens to sign in with.
    sign_in_title = "signIn.title",
    /// The text under them.
    sign_in_text = "signIn.text",
    /// What went wrong there.
    sign_in_error = "signIn.error",
    /// The top of the start page's cover.
    sign_in_cover_top = "signIn.coverTop",
    /// Its bottom.
    sign_in_cover_bottom = "signIn.coverBottom",
    /// The clouds on it.
    sign_in_cover_art = "signIn.coverArt",
    /// Behind the mark in the middle of a QR code.
    qr_mark = "qr.mark",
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
    /// What a message says in the line over the text being written, and in that of pinned ones.
    strip_text = "strip.text",
    /// The icons of their buttons; #00000000 for that of other icon buttons.
    strip_button = "strip.button",
    /// The icon of a reply or an edit in the first of them.
    strip_icon = "strip.icon",
    /// The bar at its left.
    pinned_bar = "pinned.bar",
    /// The strip of pinned messages.
    pinned_bg = "pinned.bg",
    /// Days between messages.
    service_color = "service.text",
    /// Its text.
    unread_bar_color = "unreadBar.text",
    /// Behind it.
    unread_bar_bg = "unreadBar.bg",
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

impl NightPalette {
    /// Takes the colors of people and chats from `color`, too: `order` has the numbers of
    /// their tokens, from 1, and is gone through with their IDs. After [`Self::install`].
    pub fn install_peers(color: impl Fn(&str) -> u32, order: &[u8]) {
        let of = |tokens: [&str; 8], number: u8| {
            let token = tokens.get(usize::from(number).wrapping_sub(1));
            rgba(color(token.unwrap_or(&tokens[0])))
        };
        let peer = |&number: &u8| Peer {
            name: of(PEERS, number),
            picture: [of(PICTURES, number), of(PICTURE_ENDS, number)],
        };
        PEER_COLORS.set(order.iter().map(peer).collect());
    }

    /// The color of the name of the person or chat `id`.
    pub fn peer(id: i64) -> Rgba {
        if Self::is_selected() {
            return Self::selected_from();
        }
        colors_of(id).name
    }

    /// What is drawn now is in a selected message.
    pub fn is_selected() -> bool {
        IN_SELECTED.get()
    }

    /// What `draw` makes with the colors of what is in a selected message if it `is_selected`,
    /// and with the usual ones if not.
    pub fn in_message<T>(is_selected: bool, draw: impl FnOnce() -> T) -> T {
        let before = IN_SELECTED.replace(is_selected);
        let drawn = draw();
        IN_SELECTED.set(before);
        drawn
    }

    /// The colors at the top and at the bottom of their picture without a photo.
    pub fn picture(id: i64) -> [Rgba; 2] {
        colors_of(id).picture
    }
}

fn colors_of(id: i64) -> Peer {
    PEER_COLORS.with_borrow(|peers| {
        let count = u64::try_from(peers.len()).unwrap_or(1).max(1);
        let at = usize::try_from(id.unsigned_abs() % count).unwrap_or(0);
        *peers
            .get(at)
            .expect("NightPalette::install_peers runs before anything is drawn")
    })
}

fn palette() -> Palette {
    let palette = PALETTE
        .get()
        .expect("NightPalette::install runs before anything is drawn");
    if NightPalette::is_selected() {
        palette.of_selected()
    } else {
        palette
    }
}

impl Palette {
    /// These where they are in a selected message.
    fn of_selected(self) -> Self {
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
            ..p
        }
    }
}

#[cfg(test)]
mod tests;
