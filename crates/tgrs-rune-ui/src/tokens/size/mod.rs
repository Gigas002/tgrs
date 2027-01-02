//! The gaps and text sizes, from the shared design tokens.

use std::cell::Cell;

thread_local! {
    /// Rune builds what it draws on one thread.
    static SIZES: Cell<Option<Sizes>> = const { Cell::new(None) };
}

macro_rules! sizes {
    ($($(#[$doc:meta])* $role:ident = $token:literal,)*) => {
        #[derive(Clone, Copy)]
        struct Sizes {
            $($role: f32,)*
        }

        /// The sizes by what they are for, in logical pixels.
        pub struct Size;

        impl Size {
            /// Takes every size from `size`, which knows them by token name. Has to run
            /// before anything is drawn, on the same thread; what is drawn after another call
            /// has its sizes.
            pub fn install(size: impl Fn(&str) -> f32) {
                SIZES.set(Some(Sizes { $($role: size($token),)* }));
            }

            $($(#[$doc])* pub fn $role() -> f32 {
                sizes().$role
            })*
        }
    };
}

sizes! {
    /// Gap inside a control; smaller in the compact mode, as the other gaps.
    xs = "space.xs",
    /// Gap between related items.
    sm = "space.sm",
    /// Padding of a panel.
    md = "space.md",
    /// Between sections, and at the sides of the messages.
    lg = "space.lg",
    /// Corners of buttons and text boxes.
    radius = "radius.control",
    /// Corners of chips and the search box.
    pill = "radius.pill",
    /// The widest a bubble gets.
    bubble_width = "message.maxWidth",
    /// At the sides of what is in a bubble.
    bubble_x = "message.paddingX",
    /// Over and under what is in a bubble.
    bubble_y = "message.paddingY",
    /// Corners of a bubble.
    bubble_radius = "message.radiusLarge",
    /// The corner of a bubble at who wrote it.
    bubble_tail = "message.radiusSmall",
    /// Width of the picture beside a message.
    message_avatar = "message.avatarSize",
    /// Text of times and badges.
    micro = "text.micro",
    /// Text of subtitles and snippets.
    small = "text.small",
    /// Text of messages and names.
    body = "text.body",
    /// Titles of panes and panels.
    heading = "text.heading",
    /// The sign-in screen's title.
    title = "text.title",
    /// Corners of a floating notice.
    toast_radius = "toast.radius",
    /// At the sides of its text.
    toast_x = "toast.paddingX",
    /// Over and under its text.
    toast_y = "toast.paddingY",
    /// The letters in a picture, as a part of its width.
    avatar_letters = "avatar.letters",
    /// The dot of someone online, without the ring around it.
    online_size = "avatar.onlineSize",
    /// From the dot to the picture's right.
    online_right = "avatar.onlineRight",
    /// The narrowest a count gets.
    badge_width = "badge.minWidth",
    /// A picture in the chat list.
    chat_avatar = "chatList.avatarSize",
    /// Between it and the text beside it.
    chat_gap = "chatList.gap",
    /// Between a name and the last message.
    chat_line_gap = "chatList.lineGap",
    /// The check marks before the time.
    chat_mark = "chatList.markSize",
    /// Between them and the time.
    chat_mark_gap = "chatList.markGap",
    /// At the sides of the text in the search box.
    search_x = "search.paddingX",
    /// Over and under it.
    search_y = "search.paddingY",
    /// From the search box of the chat list to its edge.
    search_left = "search.marginLeft",
    /// The same at its right.
    search_right = "search.marginRight",
    /// Between a side panel and what is beside it: dragged, it sizes the panel; with 0 the edge itself is.
    splitter = "splitter.width",
    /// The icon before the names of groups, channels and bots.
    chat_kind = "chatList.kindSize",
    /// A small picture before a last message.
    chat_sign = "chatList.pictureSize",
    /// The mark of a pinned chat.
    chat_pin_size = "chatList.pinSize",
    /// Over the first message of a group.
    message_gap = "message.gap",
    /// Over the others of a group.
    group_gap = "message.groupGap",
    /// Under each message.
    message_gap_below = "message.gapBelow",
    /// Under the last message of a chat.
    list_bottom = "message.listBottom",
    /// At the side of a message where it stands.
    message_margin = "message.margin",
    /// At its other side, the least there is.
    message_far_margin = "message.farMargin",
    /// Between the picture of a person and a message.
    message_avatar_gap = "message.avatarGap",
    /// A line of its text, for each pixel of the text.
    message_line = "message.lineHeight",
    /// The line of its name, for each pixel of that.
    name_line = "message.nameHeight",
    /// Between what is in a message.
    part_gap = "message.partGap",
    /// The text of days between messages.
    service_text = "service.textSize",
    /// At the sides of that text.
    service_x = "service.paddingX",
    /// Over it.
    service_top = "service.paddingTop",
    /// Under it.
    service_bottom = "service.paddingBottom",
    /// Over a day between messages.
    service_margin_top = "service.marginTop",
    /// Under it.
    service_margin_bottom = "service.marginBottom",
    /// The text of the line over new messages.
    unread_bar_text = "unreadBar.textSize",
    /// Over and under it.
    unread_bar_y = "unreadBar.paddingY",
    /// Over that line.
    unread_bar_top = "unreadBar.marginTop",
    /// Under it.
    unread_bar_bottom = "unreadBar.marginBottom",
    /// A line of the time, for each pixel of its text.
    time_line = "message.timeHeight",
    /// Between the last line of a text and the time in it.
    time_gap = "message.timeGap",
    /// How far the time is out of what else is in a message, to the right.
    time_right = "message.timeRight",
    /// The same to the bottom.
    time_down = "message.timeDown",
    /// The check marks after the time.
    message_mark = "message.markSize",
    /// Between the time and them.
    message_mark_gap = "message.markGap",
    /// The room for one check mark.
    sent_room = "message.sentRoom",
    /// The room for two.
    read_room = "message.readRoom",
    /// The room for one check mark.
    chat_sent_room = "chatList.sentRoom",
    /// The room for two.
    chat_read_room = "chatList.readRoom",
    /// The bar beside a quote.
    quote_bar = "quote.barWidth",
    /// The corners of a quote.
    quote_radius = "quote.radius",
    /// Between the bar and the text.
    quote_left = "quote.paddingLeft",
    /// At the right of the text.
    quote_right = "quote.paddingRight",
    /// Over it.
    quote_top = "quote.paddingTop",
    /// Under it.
    quote_bottom = "quote.paddingBottom",
    /// Between who is quoted and what they said.
    quote_line_gap = "quote.lineGap",
    /// Over and under a quote.
    quote_margin = "quote.margin",
    /// The text of a quote.
    quote_text = "quote.textSize",
    /// Between reactions.
    reaction_gap = "reaction.gap",
    /// Over the reactions to a message.
    reaction_margin = "reaction.margin",
    /// A reaction as a pill.
    reaction_height = "reaction.height",
    /// The space for its emoji.
    reaction_image = "reaction.image",
    /// Between the emoji and how many chose it.
    reaction_image_gap = "reaction.imageGap",
    /// At the left of the emoji.
    reaction_left = "reaction.paddingLeft",
    /// At the right of how many chose it.
    reaction_right = "reaction.paddingRight",
    /// How far the reactions stand out at the left.
    reaction_inset = "reaction.inset",
    /// A button of a bot under its message.
    bot_button_height = "botButton.height",
    /// Between those, and over the first.
    bot_button_gap = "botButton.gap",
    /// At the sides of what they say.
    bot_button_x = "botButton.padding",
    /// A button to answer a bot with.
    answer_button_height = "answerButton.height",
    /// Between those.
    answer_button_gap = "answerButton.gap",
    /// At the sides of what they say.
    answer_button_x = "answerButton.padding",
    /// What they say.
    answer_button_text = "answerButton.textSize",
    /// At the left of all of them.
    answers_left = "answerButton.marginLeft",
    /// At their right.
    answers_right = "answerButton.marginRight",
    /// Over and under all of them.
    answers_y = "answerButton.marginY",
    /// A round button over the messages.
    corner_button = "cornerButton.size",
    /// Between those.
    corner_gap = "cornerButton.gap",
    /// The icon on it.
    corner_icon = "cornerButton.iconSize",
    /// Between it and the edge of the messages.
    corner_right = "cornerButton.marginRight",
    /// Under the lowest.
    corner_bottom = "cornerButton.marginBottom",
    /// How far up the messages are scrolled until the lowest is there.
    corner_after = "cornerButton.after",
    /// How far how many are unread stands out over it.
    corner_count_up = "cornerButton.countUp",
    /// How high that is at the middle of its top.
    corner_count = "cornerButton.countHeight",
    /// Its text there.
    corner_count_text = "cornerButton.countTextSize",
    /// The circle a press fills in a button with an icon alone; all of the button if 0.
    icon_ripple = "iconButton.ripple",
    /// The bar at the top of a window with a frame of its own.
    title_bar = "windowTitle.height",
    /// One of its buttons.
    title_button = "windowTitle.buttonWidth",
    /// Before the open chat's name.
    header_left = "header.paddingLeft",
    /// After its last button.
    header_right = "header.paddingRight",
    /// Between the name and what is under it.
    header_line_gap = "header.lineGap",
    /// The icons of its buttons.
    header_icon = "header.iconSize",
    /// Around those.
    header_button = "header.buttonPadding",
    /// Beside that of the menu.
    header_menu = "header.menuPadding",
    /// Between the buttons.
    header_gap = "header.buttonGap",
    /// At the sides of where messages are written.
    composer_x = "composer.paddingX",
    /// Over and under it.
    composer_y = "composer.paddingY",
    /// The icons of its buttons.
    composer_icon = "composer.iconSize",
    /// Around those.
    composer_button = "composer.buttonPadding",
    /// Between the buttons.
    composer_gap = "composer.buttonGap",
    /// Beside the text.
    composer_text = "composer.textPadding",
    /// Between it and the buttons beside it.
    search_gap = "search.buttonGap",
    /// Around the icons of those.
    search_button = "search.buttonPadding",
    /// The narrowest menu.
    menu_min_width = "menu.minWidth",
    /// Between the sides of a menu and its entries.
    menu_padding_x = "menu.paddingX",
    /// Over the first entry and under the last.
    menu_padding_y = "menu.paddingY",
    /// The corners of an entry under the pointer.
    menu_entry_radius = "menu.entryRadius",
    /// The icons in a menu.
    menu_icon_size = "menu.iconSize",
    /// Between an icon and its text.
    menu_icon_gap = "menu.iconGap",
    /// A box of settings, of a search and of what else opens over the window.
    drawer_width = "drawer.width",
    /// Its height; 0 for that of what is in it.
    drawer_height = "drawer.height",
    /// Its corners.
    drawer_radius = "drawer.radius",
    /// From the top of the window to it; 0 for the middle.
    drawer_top = "drawer.top",
    /// The text of the lines about a message: a reply or an edit, and pinned ones.
    strip_text = "strip.textSize",
    /// The icons of their buttons.
    strip_button = "strip.buttonSize",
    /// Around those.
    strip_button_padding = "strip.buttonPadding",
    /// Under their text, besides what centers it.
    strip_bottom = "strip.paddingBottom",
    /// The line of a reply or an edit; 0 for that of its text.
    banner_height = "banner.height",
    /// Before what is in it.
    banner_left = "banner.paddingLeft",
    /// After its button.
    banner_right = "banner.paddingRight",
    /// Over and under it.
    banner_y = "banner.paddingY",
    /// Its icon of a reply or an edit; 0 for none.
    banner_icon = "banner.iconSize",
    /// Between the text and the button.
    banner_gap = "banner.gap",
    /// Between whom it is to and what they said.
    banner_line_gap = "banner.lineGap",
    /// Between the icon and the text.
    banner_icon_gap = "banner.iconGap",
    /// How far the line at the edge of a bar over or under the messages is out of it, over what is next to it: 0 or 1.
    edge_out = "edge.out",
    /// Before that bar.
    pinned_left = "pinned.paddingLeft",
    /// After the button.
    pinned_right = "pinned.paddingRight",
    /// The bar.
    pinned_bar = "pinned.barWidth",
    /// Its height.
    pinned_bar_height = "pinned.barHeight",
    /// Between it and the text.
    pinned_bar_gap = "pinned.barGap",
    /// Between the text and the button.
    pinned_gap = "pinned.gap",
    /// Between the title and what the message says.
    pinned_line_gap = "pinned.lineGap",
    /// The icon of the button that lists them.
    pinned_list = "pinned.listSize",
    /// Between a picture from edge to edge of its bubble and what is over or under it.
    picture_gap = "picture.gap",
    /// Between the pictures of an album from edge to edge.
    picture_tile_gap = "picture.tileGap",
    /// Between the edges of such a picture and the time on it.
    picture_time_margin = "picture.timeMargin",
    /// At the sides of that time.
    picture_time_x = "picture.timePaddingX",
    /// Over and under it.
    picture_time_y = "picture.timePaddingY",
    /// The circle of a file.
    file_size = "file.size",
    /// The picture of a document in its place.
    file_picture = "file.picture",
    /// The icon in the circle.
    file_icon = "file.icon",
    /// At the left of a file.
    file_indent = "file.indent",
    /// Between the circle and what is beside it.
    file_gap = "file.gap",
    /// How much lower than the circle the name of a file begins.
    file_text_top = "file.textTop",
    /// Between that name and the size.
    file_line_gap = "file.lineGap",
    /// Over a file under something else.
    file_top = "file.marginTop",
    /// Under a file with something else under it.
    file_bottom = "file.marginBottom",
    /// Over and under a file beside others, or beside its text there.
    file_album_margin = "file.albumMargin",
    /// The least width of what is in a message with a file.
    file_min_width = "file.minWidth",
    /// The largest sticker, where they float.
    sticker_size = "sticker.size",
    /// A round video message there.
    round_video_size = "roundVideo.size",
    /// Each of two or three emoji without a text there.
    large_emoji = "largeEmoji.size",
    /// One alone there.
    lone_emoji = "largeEmoji.alone",
    /// A folder in the rail.
    folder_height = "folder.height",
    /// Between two of them.
    folder_gap = "folder.gap",
    /// At their sides.
    folder_x = "folder.paddingX",
    /// Between them and the buttons of the rail.
    folder_list_gap = "folder.listGap",
    /// Corners of a folder.
    folder_radius = "folder.radius",
    /// The bar at the left of the open one; 0 for none.
    folder_bar = "folder.barWidth",
    /// A folder's icon.
    folder_icon = "folder.iconSize",
    /// The space it is in the middle of.
    folder_icon_height = "folder.iconHeight",
    /// Between that and the name.
    folder_text_gap = "folder.textGap",
    /// Over the count of a folder.
    folder_badge_top = "folder.badgeTop",
    /// At its right.
    folder_badge_right = "folder.badgeRight",
    /// The narrowest space it is at the left of.
    folder_badge_room = "folder.badgeRoom",
    /// Its height; 0 for that of other counts.
    folder_badge_height = "folder.badgeHeight",
    /// At the sides of its digits if folder.badgeHeight is set.
    folder_badge_x = "folder.badgePaddingX",
    /// Cut out around it.
    folder_badge_ring = "folder.badgeRing",
    /// The circle at the right of the messages while some are selected.
    check_size = "check.size",
    /// The line around it.
    check_line_width = "check.lineWidth",
    /// Between it and the edge of the messages.
    check_right = "check.marginRight",
    /// Between it and the bottom of the bubble.
    check_bottom = "check.marginBottom",
    /// Beside the user's own messages for it, the least there is.
    check_room = "check.room",
    /// A button for the selected messages.
    selection_height = "selectionBar.height",
    /// Between those, and at the sides of all of them.
    selection_gap = "selectionBar.gap",
    /// At the sides of what they say.
    selection_padding = "selectionBar.padding",
    /// The same of the last one.
    selection_cancel_padding = "selectionBar.cancelPadding",
    /// Between what they say and how many are selected.
    selection_count_gap = "selectionBar.countGap",
    /// The corners of those.
    selection_radius = "selectionBar.radius",
    /// The corners at the sides of all of them.
    selection_outer_radius = "selectionBar.outerRadius",
    /// What they say.
    selection_text = "selectionBar.textSize",
    /// The strip of reactions over a menu.
    reactions_height = "reactionStrip.height",
    /// The space for each of them.
    reactions_tile = "reactionStrip.tile",
    /// Their emoji.
    reactions_image = "reactionStrip.image",
    /// At the sides of all of them.
    reactions_padding = "reactionStrip.padding",
    /// How far the strip stands out at the right of the menu.
    reactions_right = "reactionStrip.right",
    /// Between it and the menu.
    reactions_gap = "reactionStrip.gap",
    /// How thick a line between entries is.
    menu_line = "menu.line",
    /// Over and under it.
    menu_line_gap = "menu.lineGap",
}

fn sizes() -> Sizes {
    SIZES
        .get()
        .expect("Size::install runs before anything is drawn")
}
