//! The gaps and text sizes, from the shared design tokens.

use std::cell::Cell;

use gpui::{Pixels, px};

thread_local! {
    /// GPUI draws on one thread.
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

            $($(#[$doc])* pub fn $role() -> Pixels {
                px(sizes().$role)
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
    /// Text of subtitles and snippets.
    small = "text.small",
    /// Text of messages and names.
    body = "text.body",
    /// Titles of panes and panels.
    heading = "text.heading",
    /// The sign-in screen's title.
    title = "text.title",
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
    /// The icon before the names of groups, channels and bots.
    chat_kind = "chatList.kindSize",
    /// The mark of a pinned chat.
    chat_pin_size = "chatList.pinSize",
    /// The room for one check mark.
    chat_sent_room = "chatList.sentRoom",
    /// The room for two.
    chat_read_room = "chatList.readRoom",
    /// At the sides of the text in the search box.
    search_x = "search.paddingX",
    /// Over and under it.
    search_y = "search.paddingY",
    /// From the search box of the chat list to its edge.
    search_left = "search.marginLeft",
    /// The same at its right.
    search_right = "search.marginRight",
    /// Between it and the buttons beside it.
    search_gap = "search.buttonGap",
    /// Around the icons of those.
    search_button = "search.buttonPadding",
    /// Between a side panel and what is beside it: dragged, it sizes the panel; with 0 the edge itself is.
    splitter = "splitter.width",
    /// The icons of its buttons.
    header_icon = "header.iconSize",
    /// Around those.
    header_button = "header.buttonPadding",
    /// Beside that of the menu.
    header_menu = "header.menuPadding",
    /// The icons of its buttons.
    composer_icon = "composer.iconSize",
    /// Around those.
    composer_button = "composer.buttonPadding",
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
    /// Before the open chat's name.
    header_left = "header.paddingLeft",
    /// After its last button.
    header_right = "header.paddingRight",
    /// Between the name and what is under it.
    header_line_gap = "header.lineGap",
    /// Between the buttons.
    header_gap = "header.buttonGap",
    /// At the sides of where messages are written.
    composer_x = "composer.paddingX",
    /// Over and under it.
    composer_y = "composer.paddingY",
    /// Between the buttons.
    composer_gap = "composer.buttonGap",
    /// Beside the text.
    composer_text = "composer.textPadding",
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
    /// Corners of a floating notice.
    toast_radius = "toast.radius",
    /// At the sides of its text.
    toast_x = "toast.paddingX",
    /// Over and under its text.
    toast_y = "toast.paddingY",
}

fn sizes() -> Sizes {
    SIZES
        .get()
        .expect("Size::install runs before anything is drawn")
}
