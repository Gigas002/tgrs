# What happened, told in the status line or a notification.

## attachment

attachment-empty = No image or file on the clipboard.
attachment-not-saved = Can't save the image: { $error }
attachment-not-read = Can't read the clipboard: { $error }

## account

account-no = No { $what }: { $error }
account-sessions = sessions
account-storage-usage = storage usage
account-blocked-list = blocked list
account-privacy-settings = privacy settings
account-notification-settings = notification settings
account-logged-out = { $name }: logged out
account-cant-log-out = Can't log out { $name }: { $error }
account-confirmed = { $name }: confirmed
account-cant-confirm = Can't confirm { $name }: { $error }
account-every-other-session-logged-out = Every other session logged out
account-cant-log-out-other-sessions = Can't log out other sessions: { $error }
account-signed-out = Signed out
account-demo-cant-log-out = Demo mode has no Telegram session to log out of
account-freed = Freed { $size }
account-cant-clear-the-cache = Can't clear the cache: { $error }
account-cache-trimmed-freed = Cache trimmed: freed { $size }
account-cant-trim-the-cache = Can't trim the cache: { $error }
account-someone = Someone
account-unblocked = { $name }: unblocked
account-cant-unblock = Can't unblock { $name }: { $error }
account-cant-change-read-time = Can't change Read time: { $error }
account-cant-change = Can't change { $setting }: { $error }
ttl-updated = Timer updated
ttl-failed = Can't update timer: { $error }
contacts-added = Saved { $name } to contacts
contacts-deleted = Contact removed
contacts-shared = Shared contact { $name }
contacts-failed = Contacts error: { $error }
contacts-invalid-input = Enter “First [Last] +1234567890”
schedule-sent = Message scheduled
schedule-sent-now = Scheduled message sent now
schedule-deleted = Scheduled message deleted
schedule-failed = Schedule error: { $error }
schedule-invalid-input = Enter +15m, +2h, HH:MM, YYYY-MM-DD HH:MM, or online
stash-saved = Draft saved to stash
stash-restored = Draft restored from stash
bot-callback-failed = Bot callback error: { $error }
bot-copied-text = Copied button text
web-session-disconnected = Website disconnected
web-sessions-all-disconnected = All connected websites disconnected
extended-profile-updated = Profile setting updated
extended-profile-failed = Extended profile error: { $error }
extended-profile-invalid-birthday = Enter birthday as DD.MM or DD.MM.YYYY (or leave blank to clear)
cloud-theme-installed = Cloud theme installed
cloud-theme-created = Cloud theme “{ $title }” created
cloud-theme-updated = Cloud theme “{ $title }” updated
cloud-theme-saved = Cloud theme saved
cloud-theme-unsaved = Cloud theme removed from saved
cloud-theme-imported = Imported theme to { $path }
cloud-theme-exported = Exported theme to { $path }
cloud-theme-failed = Theme error: { $error }
cloud-theme-invalid-draft = Enter “Title #rrggbb [#out_rrggbb] [dark|light]”

## chats

chats-username-unknown = No one is @{ $username }
chats-username-invalid = @{ $username } isn't a valid username
chats-username-failed = Can't find @{ $username }: { $error }
chats-move-not-pinned = Only pinned chats can be moved: pin it first.
chats-move-first = It's already the first pinned chat.
chats-move-last = It's already the last pinned chat.
chats-move-failed = Can't move the chat: { $error }
chats-no-shared-media = No shared media: { $error }
chats-cant-because = Can't { $label }: { $reason }.
chats-cant = Can't { $label }: { $error }

## history

history-no-unread-mentions = No unread mentions
history-cant-find-mentions = Can't find mentions: { $error }
history-no-unread-reactions = No unread reactions
history-cant-find-reactions = Can't find reactions: { $error }
history-no-topics = No topics: { $error }
history-search-no-chat = Open a chat before searching messages.
history-search-results = Search results: { $count }
history-search-failed = Search failed: { $error }
history-chat = Chat #{ $id }

## media

media-cant-pause = Can't pause: { $error }
media-cant-cancel = Can't cancel: { $error }
media-it-cant-be-converted = it can't be converted
media-copied-to-clipboard = Copied to clipboard
media-image-copied = Image copied to clipboard
media-cant-show-in-folder = Can't reveal in folder: { $error }
messages-media-replaced = Media replaced
messages-media-replace-failed = Media wasn't replaced: { $error }
media-none = This message has no media.
media-opening = Opening { $name }…
media-opened = Opened { $name }
media-failed-to-open = Failed to open { $name }: { $error }
media-saved-to = Saved to { $dest }
media-failed-to-save = Failed to save { $name }: { $error }
media-downloading = Downloading { $name }…
media-no-file = no file
media-failed-to-download = Failed to download { $name }: { $error }
media-not-a-web-link = Not opened, not a web link: { $target }
media-cant-copy = Can't copy: { $error }
media-nothing-to-paste = Clipboard has no files or image
media-cant-paste = Can't paste: { $error }
media-send-no-chat = Open a chat before sending files.
media-dialog-open = The file dialog is open already.
media-send-files-to = Send files to { $name }
media-send-files = Send files
media-only-local-files = Only local files can be sent.
media-send-other-chat = Not sent: another chat was opened meanwhile.
media-cant-pick-files = Can't pick files: { $error }
media-invalid-uri = invalid URI: { $error }
media-xdg-portal-openuri-failed = XDG portal OpenURI failed: { $error }
media-not-opened-program = programs and scripts aren't opened, download the file instead
media-xdg-portal-openfile-failed = XDG portal OpenFile failed: { $error }

## messages

messages-forwarded-to = Forwarded to { $to }
messages-forwarded-many = Forwarded { $count } messages to { $to }
messages-cant-forward-to = Can't forward to { $to }
messages-forwarded-some = Forwarded { $done } of { $count } messages to { $to }
messages-cant-forward-to-because = Can't forward to { $to }: { $error }
messages-not-edited = Not edited: { $error }
messages-message-not-sent = Message not sent: { $error }
messages-open-a-chat-before-sending = Open a chat before sending files.
messages-files-not-sent =
    { $count ->
        [one] File not sent: { $error }
       *[other] Files not sent: { $error }
    }
messages-sticker-not-sent = Sticker not sent: { $error }
messages-not-sent = Not sent: { $error }
messages-cant-save-the-draft = Can't save the draft: { $error }
messages-cant-react = Can't react: { $error }
messages-the-chat = the chat
messages-photos-not-converted = Photos not converted: { $error }
messages-message-pinned = Message pinned
messages-message-unpinned = Message unpinned
messages-pin-failed = Can't pin: { $error }
messages-unpin-failed = Can't unpin: { $error }
messages-message-link-copied = Message link copied
messages-no-link = No link: { $error }
messages-reported-thank-you = Reported. Thank you.
messages-cant-report = Can't report: { $error }
messages-no-stickers = No stickers: { $error }

## file-chooser

file-chooser-needs-feature = tgrs was built without the file-chooser feature

## connection

connection-waiting-network = Waiting for network…
connection-connecting-proxy = Connecting to proxy…
connection-connecting = Connecting…
connection-updating = Updating…

## notifier

notifier-new-message = New message
notifier-open = Open

## photo

photo-is-sent-as-a-file = { $name } is sent as a file: { $error }
photo-cant-read-it = can't read it: { $error }
photo-cant-save-the-photo = can't save the photo: { $error }
photo-needs-feature = tgrs is built without the jxl feature
photo-wrong-size = the decoded image has the wrong size
photo-not-encoded = can't encode it as a JPEG: { $error }
photo-not-jxl = not a valid JPEG XL image ({ $error })
photo-no-image-header = no image header
photo-the-image-is-too-large = the image is too large
photo-the-file-is-cut-short = the file is cut short
photo-no-image-in-the-file = no image in the file
photo-the-image-is-too-wide = the image is too wide
photo-the-image-is-too-tall = the image is too tall

## theme

theme-applied = Theme applied
theme-skipped =
    { $count ->
        [one] Theme applied, but for one entry: { $first }
       *[other] Theme applied, but for { $count } entries: { $first }
    }
theme-broken = The theme stays as it was: { $why }
