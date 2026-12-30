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
}

fn sizes() -> Sizes {
    SIZES
        .get()
        .expect("Size::install runs before anything is drawn")
}
