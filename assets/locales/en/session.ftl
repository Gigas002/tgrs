# The screens every frontend draws: lists, chats, the composer, panels and menus.

## composer

composer-no-sticker-sets-installed = No sticker sets installed
composer-loading-sticker-sets = Loading sticker sets…
composer-this-set-has-no-stickers = This set has no stickers
composer-loading-stickers = Loading stickers…
composer-editing-message = Editing message #{ $id }
composer-replying-to = Replying to #{ $id }: { $quote }
composer-edit-message = Edit message
composer-reply = Reply
composer-reply-to = Reply to { $name }
composer-send-silent = Send without sound
composer-inline-bot = INLINE BOT
composer-loading = Loading…
composer-no-results = No results
composer-emoji = Emoji
composer-stickers = Stickers
composer-gifs = GIFs
composer-gif-hint = Pick a GIF search or type @gif <query> in the composer:
composer-write-a-message = Write a message...
composer-link-preview = Link preview
composer-link-disable = Disable
composer-link-above = Above text
composer-link-small = Small

## session

notice-username-rules = A username has 4-32 letters, digits or _
notice-no-forwarding = This chat doesn't allow forwarding its messages
notice-that-message-is-gone = That message is gone
notice-no-file-dialog = No file dialog on this desktop: drop files here instead
notice-sign-in = { $alert }. Not you? Review the active sessions.
notice-cant-load-your-profile = Can't load your profile
notice-no-profile = No profile
notice-profile-saved = Profile saved.
notice-today = Today
notice-unknown = Unknown
notice-copied =
    { $count ->
        [one] Copied message
       *[other] Copied { $count } messages
    }
notice-edit-not-own = Only your own messages can be edited
notice-no-caption = Stickers and round videos have no caption
notice-no-links = This message has no links
notice-not-a-reply = This message isn't a reply in this chat
notice-report-own = You can't report your own message

## overlay

overlay-report-messages-only = This chat can only be reported with its messages: select one in the chat and report it.

## auth

auth-connecting = Connecting to Telegram…
auth-connecting-hint = Initializing session
auth-welcome-title = tgrs
auth-welcome-hint = An unofficial Telegram client.
auth-start = Start Messaging
auth-phone = Sign in to Telegram
auth-phone-hint = Choose a country and enter your phone number, or sign in with a QR code.
auth-qr = Scan QR Code
auth-qr-hint = Open Telegram on your phone → Settings → Devices → Link Desktop Device.
auth-code = Verification Code
auth-code-hint = Enter the login code sent by Telegram.
auth-code-hint-phone = Enter the code sent to { $phone }.
auth-code-hint-length = Enter the { $length }-digit code sent to { $phone }.
auth-email = Email Address
auth-email-hint = Telegram requires an email address to continue.
auth-email-code = Email Code
auth-email-code-hint = Enter the verification code sent to your email.
auth-two-step = Two-Step Verification
auth-two-step-hint = Enter your Telegram cloud password.
auth-two-step-hint-with = Enter your Telegram cloud password (hint: { $hint }).
auth-register = Create Account
auth-register-hint = Enter your first name (and optional last name).
auth-ready = Ready
auth-password = Password
auth-first-name = First name
auth-placeholder = Type here…
auth-last-name-optional = Last name (optional)
auth-continue = Continue
auth-use-qr = Log in with QR Code
auth-use-phone = Log in by phone number
auth-resend-sms = Send code via SMS
auth-country-search = Search country…
auth-country-none = Choose country
auth-country-title = Select Country
auth-country-find = Search
auth-country-close = Close
auth-country-unknown = Invalid Country Code
auth-calling-code = Country code
auth-phone-number = Phone number
# Those of the page, as in Telegram Desktop.
auth-page-phone = Your Phone Number
auth-page-phone-hint = Please confirm your country code
    and enter your phone number.
auth-page-next = Next
auth-page-code-by-app = A code was sent { $how } to your other
    devices, if you have any connected.
auth-page-code-app = via Telegram
auth-page-code-hint = We've sent an activation code to your phone.
    Please enter it below.
auth-page-call = Telegram will call you in { $time }
auth-page-call-asked = Requesting a call from Telegram...
auth-page-call-made = Telegram dialed your number
auth-page-email = Choose a login email
auth-page-email-hint = You will receive Telegram login codes via email and not SMS. Please enter an email address to which you have access.
auth-page-email-code-hint = Please check your email { $email } (don't forget the spam folder) and enter the code we just sent you.
auth-page-password = Cloud password check
auth-page-password-hint = Please enter your cloud password.
auth-page-password-field = Your cloud password
auth-page-password-note = Hint: { $hint }
auth-page-submit = Submit
auth-page-name = Your Info
auth-page-name-hint = Please enter your name.
auth-page-last-name = Last name
auth-page-sign-up = Sign Up
auth-page-qr = Scan From Mobile Telegram
auth-page-use-qr = Quick log in using QR code
auth-page-use-phone = Log in using phone number
auth-qr-step-open = Open Telegram on your phone
auth-qr-step-link = Go to Settings > Devices > Link Desktop Device
auth-qr-step-scan = Scan this image to Log In
auth-unofficial-notice = Unofficial client using the Telegram API. Account recovery: recover@telegram.org

## chat

chat-view-empty = Select a chat to start messaging
chat-view-unread =
    { $count ->
        [one] { $count } unread message
       *[other] { $count } unread messages
    }
chat-view-topic = Topic: { $name }
chat-view-forum = forum
chat-view-chat = Chat { $id }
chat-view-forward = Forward ({ $count })
chat-view-copy = Copy ({ $count })
chat-view-delete = Delete ({ $count })
chat-view-cancel = Cancel
chat-view-forward-capitals = FORWARD
chat-view-delete-capitals = DELETE
chat-view-cancel-capitals = CANCEL
chat-view-pinned-message = Pinned message
chat-view-pinned-message-number = Pinned message #{ $number }
chat-view-pinned-message-previous = Previous message
chat-view-sponsored-badge = Sponsored
chat-view-recommended-badge = Recommended
chat-view-sponsored-about = About
chat-view-sponsored-open = Open
drawer-sponsored-title = About Sponsored Messages
drawer-sponsored-explain = Official sponsored messages are provided by Telegram in public channels in accordance with the Telegram API Terms of Service.

## chat-list

chat-list-archive = Archived chats
chat-list-album = { $count } media
chat-list-forum = Forum { $id }
chat-list-loading-topics = Loading topics…
chat-list-topics =
    { $count ->
        [one] { $count } topic
       *[other] { $count } topics
    }

## drawer

shortcut-send = Enter — Send message / Shift+Enter — Newline
shortcut-bold = Ctrl+B / Ctrl+I / Ctrl+U — Bold / Italic / Underline
shortcut-strike = Ctrl+Shift+X / M / P / > / N — Strike / Code / Spoiler / Quote / Clear
shortcut-format-link = Ctrl+K — Insert link in composer, or focus chat search
shortcut-mru-chat = Ctrl+Tab / Ctrl+Shift+Tab — Cycle recent chats
shortcut-edge-chat = Ctrl+Alt+Home / End — Jump to first / last chat
shortcut-quit = Ctrl+Q / Ctrl+W — Quit tgrs
shortcut-paste = Ctrl+V — Paste text, clipboard image, or copied files
shortcut-drop = Drag & drop files onto chat — Send media/files with optional caption
shortcut-edit-last = ↑ (empty composer) — Edit last outgoing message
shortcut-copy = Ctrl+C — Copy highlighted text or selected messages
shortcut-find = Ctrl+F — Search messages in current chat
shortcut-chats = Ctrl+K — Focus sidebar chat search
shortcut-next-chat = Alt+↑/↓ or Ctrl+PgUp/PgDn — Previous / Next chat
shortcut-next-folder = Ctrl+Shift+↑/↓ — Previous / Next folder
shortcut-open-pinned = Ctrl+1..8 — Open pinned chat 1..8 · Ctrl+0 Saved · Ctrl+9 Archive
shortcut-mark-read = Ctrl+R — Toggle chat read/unread
shortcut-close = Esc — Close popover, drawer, reply, or selection
shortcut-select-text = Drag inside bubble — Select text; right-click for Quote & Reply
shortcut-reply = Double-click message row — Quick reply
shortcut-jump = Click reply quote — Jump to original; click ↩ (Ctrl+Click ↓ for bottom)
shortcut-menu = Right-click chat or message — Context menu & reactions
shortcut-select = Ctrl+Click or drag across rows — Multi-select for copy/forward/delete
shortcut-inline-bot = @gif / @pic / @vid <query> — Inline bot results
shortcut-config = Config — ~/.config/tgrs/config.toml (shared by every tgrs frontend)
drawer-searching = Searching…
drawer-nothing-found = Nothing found
drawer-on = On
drawer-off = Off
drawer-always = Always { $name }
drawer-never = Never { $name }
drawer-no-exception = No exception
drawer-once-more-to-confirm = Once more to confirm
drawer-report = Report
drawer-report-hint = To Telegram's moderators, with the message
drawer-waiting-for-telegram = Waiting for Telegram…
drawer-what-is-wrong-optional = What is wrong (optional)
drawer-what-is-wrong = What is wrong
drawer-send-the-report = Send the report
drawer-reactions = Reactions
drawer-no-reactions-allowed-here = No reactions allowed here
drawer-open-a-link = Open a link
drawer-shortcuts-guide = Shortcuts & guide
drawer-edit-profile = Edit profile
drawer-saving = Saving…
drawer-save = Save
drawer-update-your-telegram-profile = Update your Telegram profile
drawer-find-username = Find @username
drawer-press-enter-to-open-the = Press Enter to open the chat
drawer-search-messages = Search messages
drawer-search-this-chat = Search this chat (from:@user after:YYYY-MM-DD)
drawer-search-date-today = Filter: Today
drawer-search-date-week = Filter: Last 7 days
drawer-search-date-clear = Clear search filters
drawer-press-enter-to-search = Press Enter to search
drawer-search-all-chats = Search all chats
drawer-search-every-chat = Search every chat
drawer-pinned-messages = Pinned messages
drawer-no-pinned-messages = No pinned messages
drawer-open-media = Open media
drawer-topics = Topics
drawer-all-messages = All messages
drawer-view-the-entire-forum = View the entire forum
drawer-forward-to = Forward to…
drawer-select-a-destination-chat = Select a destination chat
drawer-search-chats = Search chats
drawer-hide-sender-name-send-as = Hide sender name (send as copy)
drawer-forward-without-the-author-header = Forward without the author header
drawer-drop-captions = Drop media captions
drawer-drop-captions-hint = Forward media without their original captions
drawer-include-comment = Include composer text as comment
drawer-include-comment-hint = Send “{ $comment }” right after forwarding
drawer-pin-message = Pin message
drawer-pin-silent = Pin silently
drawer-pin-silent-hint = Don't notify members about this pinned message
drawer-pin-only-for-self = Pin only for me
drawer-pin-only-for-self-hint = Visible only in your copy of a private chat
drawer-pin-confirm = Pin message
drawer-no-matching-chats = No matching chats
drawer-send-media = Send media
drawer-more-files =
    { $count ->
        [one] +{ $count } more file
       *[other] +{ $count } more files
    }
drawer-optional-caption = Optional caption
drawer-send-as-photo = Send as compressed photo
drawer-fast-inline-preview = Fast inline preview
drawer-send-as-file = Send as original file
drawer-no-compression = No compression
drawer-media-spoiler = Hide with spoiler
drawer-media-spoiler-hint = Blur media until the recipient clicks it
drawer-move-up = Move up
drawer-move-down = Move down
drawer-send-ctrl-enter = Send with Ctrl+Enter
drawer-send-ctrl-enter-hint = Press Ctrl+Enter to send; Enter inserts a newline
drawer-active-sessions = Active sessions
drawer-loading = Loading…
drawer-terminate-all-other-sessions = Terminate all other sessions
drawer-log-out-all-other-devices = Log out all other devices
drawer-current = { $location } · current
drawer-new-unconfirmed = { $location } · { $last_active } · new, unconfirmed
drawer-its-me = It's me
drawer-storage-cache = Storage & cache
drawer-clear-all-cache = Clear all cache ({ $size })
drawer-cached-files =
    { $count ->
        [one] { $count } cached file
       *[other] { $count } cached files
    }
drawer-files =
    { $count ->
        [one] { $size } ({ $count } file)
       *[other] { $size } ({ $count } files)
    }
drawer-downloads = Downloads
drawer-no-downloads-yet = No downloads yet
drawer-clear-finished = Clear finished
drawer-cancel = Cancel
drawer-blocked-users = Blocked users
drawer-nobody-is-blocked = Nobody is blocked
drawer-unblock = Unblock
drawer-privacy-security = Privacy & security
drawer-ttl-settings = Auto-delete & Account TTL
drawer-ttl-settings-hint = Global auto-delete timer and account self-destruct inactivity period
drawer-mute-duration = Mute notifications for…
drawer-chat-auto-delete = Chat auto-delete timer
drawer-global-auto-delete = Global auto-delete: { $label }
drawer-account-ttl = If away for: { $label }
drawer-seen-by = Seen by
drawer-seen-by-none = No read receipts yet
drawer-contacts = Contacts
drawer-contacts-hint = Search, add, share, or remove Telegram contacts
drawer-search-contacts = Search contacts…
drawer-no-contacts = No matching contacts
drawer-add-contact = Add contact…
drawer-add-contact-hint = Type “First [Last] +1234567890” and press Enter
drawer-share-contact = Share
drawer-remove-contact = Delete
drawer-show-read-date = Show read date
drawer-notifications = Notifications
drawer-menu = Menu
main-menu-version = Version { $version }
drawer-settings = Settings
drawer-connection = Connection type
drawer-connection-direct = Direct; [telegram.proxy] of config.toml sets a proxy
drawer-connection-proxied = Through the proxy of config.toml
drawer-by-itself = Direct
drawer-by-proxy = Proxy
drawer-theme = Theme
drawer-theme-hint = theme.toml, which is applied as soon as it is saved
drawer-faq = Telegram FAQ
drawer-settings-hint = Profile, notifications, privacy, storage, and shortcuts
drawer-log-out = Log out
drawer-log-out-hint = Sign out and clear this local session
drawer-advanced = Advanced
drawer-advanced-hint = Storage, cache, and downloads
drawer-privacy-section-hint = Privacy rules, blocked users, and active sessions
drawer-my-profile = My profile
drawer-how-others-see-you = How others see you
drawer-change-first-name-last-name = Change first name, last name, bio, or @username
drawer-saved-messages = Saved Messages
drawer-your-cloud-notes = Your cloud notes
drawer-search-messages-across-every-chat = Search messages across every chat
drawer-open-a-public-chat-or = Open a public chat or user
drawer-view-and-terminate-devices = View and terminate devices
drawer-inspect-and-clear-the-tdlib = Inspect and clear the cache
drawer-active-and-recent-file-transfers = Active and recent file transfers
drawer-manage-blocked-senders = Manage blocked senders
drawer-read-dates-and-privacy-rules = Read dates and privacy rules
drawer-configure-desktop-alerts = Configure desktop alerts
drawer-keyboard-and-mouse-reference = Keyboard and mouse reference
drawer-chat-info = Chat Info
drawer-chat = Chat #{ $id }
drawer-open-chat = Open chat
bubble-copy-code = Copy
bubble-file-download = Download
bubble-file-cancel = Cancel
bubble-file-open = Open With
bubble-code-label = Code
bubble-expand-quote = Show more
bubble-collapse-quote = Show less
drawer-unmute = Unmute
drawer-mute = Mute
drawer-unpin = Unpin
drawer-pin = Pin
drawer-unarchive = Unarchive
drawer-archive = Archive
drawer-no-shared-yet = No shared { $tab } yet
drawer-media = Media
drawer-load-more = Load more
drawer-members = MEMBERS · { $count }

## menu

menu-view-profile = View profile
menu-mute-for = Mute for…
menu-mute-notifications = Mute notifications
menu-auto-delete = Auto-delete timer…
menu-seen-by = Seen by…
menu-add-contact = Add contact
menu-open-contact-chat = Open contact chat
menu-once-more-to-confirm = Once more to confirm: { $label }
menu-move-pinned-up = Move pinned up
menu-move-pinned-down = Move pinned down
menu-reply = Reply
menu-quote-reply = Quote & Reply
menu-copy-selected-text = Copy selected text
menu-copy-text = Copy text
menu-copy-code = Copy code
menu-hide-spoiler = Hide spoiler
menu-reveal-spoiler = Reveal spoiler
menu-edit = Edit
menu-replace-media = Replace media…
menu-forward = Forward
menu-go-to-replied-message = Go to replied message
menu-open-link = Open link
menu-unpin = Unpin
menu-pin = Pin
menu-select = Select
menu-copy-message-link = Copy message link
menu-more-reactions = More reactions…
menu-open-media = Open media
menu-save-media = Save media
menu-copy-image = Copy image
menu-copy-filename = Copy filename
menu-show-in-folder = Show in folder
menu-report = Report
menu-copy-phone-number = Copy Phone Number
menu-telegram-block = Block user
menu-telegram-block-bot = Stop and block bot
menu-telegram-copy-filename = Copy Filename
menu-telegram-copy-image = Copy Image
menu-telegram-copy-message-link = Copy Message Link
menu-telegram-copy-post-link = Copy Post Link
menu-telegram-copy-selected-text = Copy Selected Text
menu-telegram-copy-text = Copy Text
menu-telegram-save-media = Save to Downloads
menu-telegram-show-in-folder = Show in Folder
menu-telegram-unblock = Unblock user
menu-telegram-view-channel = View channel info
menu-telegram-view-group = View group info
menu-delete-for-me = Delete for me
menu-delete-for-everyone = Delete for everyone
composer-schedule-message = Schedule message…
composer-view-scheduled = Scheduled messages
composer-stash-draft = Stash draft
drawer-schedule-message = Schedule message
drawer-schedule-placeholder = +15m, +2h, 14:30, 2026-01-02 10:00, or online
drawer-schedule-hint = Press Enter to schedule
drawer-scheduled-messages = Scheduled messages
drawer-no-scheduled = No scheduled messages
drawer-send-now = Send now
drawer-delete-scheduled = Delete
drawer-when-online = When online
drawer-stash = Message Stash
drawer-stash-hint = Saved local drafts ready to restore
drawer-stash-empty = No stashed drafts
drawer-stash-delete = Remove
composer-bot-start = Start bot (/start)
drawer-web-sessions = Connected websites
drawer-web-sessions-hint = Manage Telegram Login Widget authorizations
drawer-no-web-sessions = No connected websites
drawer-disconnect-website = Disconnect
drawer-disconnect-all-websites = Disconnect all websites
drawer-profile-qr = Profile QR code
drawer-profile-qr-copy = Copy profile link
drawer-extended-profile = Birthday, channel & accent
drawer-extended-profile-hint = Edit birthday, personal channel, and profile accent color
drawer-birthday-placeholder = DD.MM or DD.MM.YYYY (empty to clear)
drawer-save-birthday = Save birthday
drawer-unlink-channel = Unlink personal channel
drawer-link-channel = Link channel: { $title }
drawer-accent-color = Profile accent: { $label }
drawer-hide-phone = Hide phone number in profile
drawer-hide-phone-hint = Mask phone numbers on screen for privacy
drawer-cloud-themes = Themes & Cloud Editor
drawer-cloud-themes-hint = Import/export .tdesktop-theme and manage cloud themes
drawer-no-cloud-themes = No cloud themes found
drawer-create-cloud-theme = Create cloud theme…
drawer-create-cloud-theme-hint = Title #accent [#out] [dark|light]
drawer-edit-cloud-theme = Edit
drawer-save-cloud-theme = Save
drawer-unsave-cloud-theme = Unsave
drawer-import-tdesktop-theme = Import .tdesktop-theme / .tdesktop-palette
drawer-import-tdesktop-theme-hint = Path to .tdesktop-theme or .tdesktop-palette file
drawer-export-tdesktop-theme = Export current theme.toml to .tdesktop-theme
drawer-cloud-theme-editor = Cloud Theme Editor

## message

bubble-you = You
bubble-unknown = Unknown
bubble-edited = edited { $time }{ $suffix }
bubble-message = Message
bubble-reply = Reply
bubble-message-number = Message #{ $id }
bubble-story = Story
bubble-replied-to-story = Replied to story
bubble-forwarded-from = Forwarded from { $name }

## question

question-sure = Are you sure?
question-continue = Continue
question-no = Cancel
question-no-undo = This action cannot be undone.
question-delete =
    { $count ->
        [one] Do you want to delete this message?
       *[other] Do you want to delete { $count } messages?
    }
question-delete-yes = Delete
question-delete-for-other = Also delete for { $person }
question-delete-for-everyone = Delete for everyone
question-delete-hint-everyone =
    { $count ->
        [one] This will delete it for everyone in this chat.
       *[other] This will delete them for everyone in this chat.
    }
question-delete-hint-me =
    { $count ->
        [one] This will delete it just for you.
       *[other] This will delete them just for you.
    }
question-delete-hint-me-in-chat =
    { $count ->
        [one] This will delete it just for you, not for other participants of the chat.
       *[other] This will delete them just for you, not for other participants of the chat.
    }
question-delete-contact = Are you sure you want to delete { $contact } from your contact list?
question-pin = Would you like to pin this message?
question-pin-in-group = Pin this message in the group?
question-pin-for-other = Also pin for { $person }
question-notify = Notify all members
question-unpin = Would you like to unpin this message?
question-clear = Are you sure you want to delete all message history with { $contact }?
question-clear-group = Are you sure you want to delete all messages in "{ $group }"?
question-clear-saved = Are you sure you want to delete all your saved messages?
question-clear-hint-me = This will clear history just for you, not for other participants of the chat.
question-leave-channel = Are you sure you want to leave this channel?
question-leave-group = Are you sure you want to leave this group?
question-leave-yes = Leave
question-log-out = Are you sure you want to log out?
question-terminate = Do you want to terminate this session?
question-terminate-others = Are you sure you want to terminate all other sessions?
question-terminate-yes = Terminate
question-disconnect = Are you sure you want to disconnect all websites where you logged in with Telegram?
question-disconnect-yes = Disconnect
question-clear-cache = Do you want to clear the cache? What was in it is loaded again when it is needed.
question-clear-cache-yes = Clear

## The buttons of the window, where tgrs draws its frame
window-minimize = Minimize
window-maximize = Maximize
window-restore = Restore
window-close = Close
