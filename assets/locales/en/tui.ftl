# What only the terminal frontend shows.

## backend

tui-builtin-explorer = No file dialog on this desktop: using the built-in explorer

## app

tui-editor-failed = The editor failed: { $error }

## archive-list

tui-archive-list-archive = Archive
tui-archive-list-no-archived-chats = No archived chats

## chat-list

tui-chat-list-archive-first = Open the archive to act on its chats.
tui-chat-list-folder = Folder: { $folder } ([ / ] to switch)
tui-chat-list-search-chats = Search chats
tui-chat-list-chats = Chats
tui-chat-list-chats-folder = Chats [{ $folder }]

## chat

tui-chat-select-message-first = Select a message first.
tui-chat-selection-cleared = Selection cleared
tui-chat-selected = { $count } selected · f forward · y copy · d delete · Esc clear
tui-chat-empty = Select a chat to start messaging
tui-chat-loading = Loading…
tui-chat-chat = Chat
tui-chat-selected-short = { $count } selected · f fwd · y copy · d del
tui-chat-pinned-more = { $preview } · +{ $count } pinned
tui-chat-pinned = { $icon } Pinned
tui-chat-to-browse = {"  "}{ $keys } to browse
tui-chat-no-preview = (no preview)
tui-chat-sponsored-hint = O open · I info

## command-guide

tui-guide-title = Command Guide
tui-guide-heading = Command Guide - Keybindings
tui-guide-hint = Scroll: ↑/↓ PgUp/PgDn  |  Close: Esc or Alt+F1
tui-guide-everywhere = Everywhere
tui-guide-chat-list = Chat List
tui-guide-archive-list = Archive List
tui-guide-topic-list = Topic List
tui-guide-chat = Chat
tui-guide-prompt = Prompt
tui-guide-message-actions = Message Actions
tui-guide-send-images-as = Send Images As
tui-guide-pinned-messages = Pinned Messages
tui-guide-reaction-and-url-picker = Reaction and URL Picker
tui-guide-sticker-picker = Sticker Picker
tui-guide-chat-actions = Chat Actions
tui-guide-profile = Profile
tui-guide-open-chat-by-username = Open Chat by Username
tui-guide-edit-profile = Edit Profile
tui-guide-report = Report
tui-guide-blocked-list = Blocked List
tui-guide-sessions = Sessions
tui-guide-forward = Forward
tui-guide-downloads = Downloads
tui-guide-storage = Storage
tui-guide-notification-settings = Notification Settings
tui-guide-privacy = Privacy
tui-guide-leader-menu = Leader Menu (Space)
tui-guide-media = Media
tui-guide-media-hint = {"  "}Media is opened with the default application (via XDG desktop portal), e.g. mpv or an image viewer.
tui-guide-media-downloads = {"  "}Downloads are saved to { $folder }.
tui-guide-mouse = Mouse
tui-guide-mouse-scroll = {"  "}Scroll: chat list / chat to move selection or messages.
tui-guide-mouse-chats = {"  "}Chat list: first click focuses list, second click opens selected chat.
tui-guide-mouse-menus = {"  "}Menus: click a row to select it; click the selected row again to activate.
tui-guide-mouse-stickers = {"  "}Stickers: click a sticker to select it and click again to send; click a set tab to switch sets.
tui-guide-mouse-sets = {"  "}Sticker sets: Tab / Shift+Tab switches sets; scroll moves the sticker selection.
tui-guide-configuration = Configuration
tui-guide-keymap-file = Keybindings can be customized by editing:
tui-guide-format = Format:
tui-guide-components = Available components: core_window, chat_list, archive_list, topic_list, chat, prompt, command_guide, search_overlay, message_actions, file_upload_explorer, pinned_messages_popup, picker, sticker_picker, chat_actions, profile, find_chat, edit_profile, report, blocked_list, sessions, forward, downloads, storage, notification_settings, privacy, leader_menu, send_as
tui-guide-example = Example:
tui-guide-multiple-keys = Multiple keys...

## core

tui-open-a-chat-first = Open a chat first.
tui-own-profile-unknown = Your profile isn't known yet.
tui-not-own-profile = Only your own profile can be edited.
tui-sticker-no-chat = Open a chat before sending a sticker.

## file-upload-explorer

tui-explorer-not-a-file = Selected path is not a file: { $name }
tui-explorer-attached = Attached { $name }
tui-explorer-dir = dir
tui-explorer-file = file
tui-explorer-title = File Upload
tui-explorer-entries =
    { $count ->
        [one] [{ $count } entry]
       *[other] [{ $count } entries]
    }
tui-explorer-selected = Selected: { $name } ({ $kind })
tui-explorer-hint = Enter=upload  a=attach more  Esc/q=cancel
tui-explorer-hint-attached = Enter=upload with the { $count } attached  a=attach more  Esc/q=close

## popup

tui-popup-every-chat = every chat
tui-popup-external-editor = Edit in the external editor
tui-popup-react = React { $emoji }
tui-popup-message = Message
tui-popup-chat = Chat

## prompt

tui-prompt-hint = Press { $keys } to write a message
tui-prompt-editing-message = Editing message
tui-prompt-message-topic = Message { $name } › { $topic }
tui-prompt-message-to = Message { $name }
tui-prompt-message = Message
tui-prompt-without-sound = { $icon } without sound · { $title }
tui-prompt-replying-to-message = Replying to message
tui-prompt-replying-to-long = Replying to: { $quote }...
tui-prompt-replying-to = Replying to: { $quote }

## reply-message

tui-replying-to = Replying to

## status-bar

tui-status-bar-menu = menu
tui-status-bar-help = help
tui-status-bar-quit = quit
tui-status-bar-send = send
tui-status-bar-leave = leave
tui-status-bar-open = open
tui-status-bar-chat-actions = chat actions
tui-status-bar-message-actions = message actions
tui-status-bar-write = write

## title-bar

tui-title-bar-connected-as = Connected as
tui-title-bar-loading = Loading...

## topic-list

tui-topic-list-topics = Topics
tui-topic-list-loading-topics = Loading topics…

## preview

tui-preview-no-preview = [no preview]
tui-preview-loading-preview = [loading preview…]

## list-row

tui-list-row-draft = Draft:
tui-list-row-no-messages = No messages
tui-list-row-you = You

## message

tui-message-reply-to = ↩️ Reply to:{" "}
tui-message-edited-plain = {"["}edited]
tui-message-reply-to-plain = <-- Reply to:{" "}
tui-message-story = Story
tui-message-unknown = Unknown
tui-message-original-message = Original message
tui-message-photo = photo
tui-message-video = video
tui-message-gif = gif
tui-message-audio = audio
tui-message-voice = voice
tui-message-video-message = video message
tui-message-sticker = sticker
tui-message-file = file
tui-message-album = album
