# What the domain model calls things: labels, states and formatted values.

## activity

activity-typing = typing…
activity-typing-named = { $name } is typing…
activity-recording-voice = recording a voice message…
activity-recording-voice-named = { $name } is recording a voice message…
activity-recording-video = recording a video…
activity-recording-video-named = { $name } is recording a video…
activity-sending-file = sending a file…
activity-sending-file-named = { $name } is sending a file…
activity-choosing-sticker = choosing a sticker…
activity-choosing-sticker-named = { $name } is choosing a sticker…
activity-busy = busy…
activity-busy-named = { $name } is busy…
activity-two-typing = { $first } and { $second } are typing…
activity-two-busy = { $first } and { $second } are busy…
activity-many-busy = { $first } and { $others } others are busy…

## storage

storage-files =
    { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
storage-summary = Files { $size } ({ $files }) · Database { $database } · Log { $log }
storage-other-files = Other files
storage-chat = Chat { $id }

## calls

message-video-call = 📹 Video Call
message-video-call-lasted = 📹 Video Call ({ $seconds }s)
message-call = 📞 Call
message-call-lasted = 📞 Call ({ $seconds }s)
message-video-chat-ended = 📹 Video chat ended
message-video-chat-lasted = 📹 Video chat ended ({ $seconds }s)
store-archived-chats = Archived chats

## alert

alert-title = { $sender } in { $chat }

## chat

chat-all = All
chat-unread = Unread
chat-personal = Personal
chat-groups = Groups
chat-channels = Channels
chat-archive = Archive

## chat-command

chat-command-unmute = unmute
chat-command-mute = mute
chat-command-unarchive = unarchive
chat-command-archive = archive
chat-command-unpin-chat = unpin chat
chat-command-pin-chat = pin chat
chat-command-mark-as-read = mark as read
chat-command-mark-as-unread = mark as unread
chat-command-unblock = unblock
chat-command-block = block
chat-command-report = report
chat-command-clear-history = clear history
chat-command-clear-history-for-everyone = clear history for everyone
chat-command-leave-channel = leave channel
chat-command-leave-group = leave group
chat-command-delete-chat = delete chat
chat-command-unmuted = unmuted
chat-command-muted = muted
chat-command-unarchived = unarchived
chat-command-archived = archived
chat-command-unpinned = unpinned
chat-command-pinned = pinned
chat-command-marked-as-read = marked as read
chat-command-marked-as-unread = marked as unread
chat-command-unblocked = unblocked
chat-command-blocked = blocked
chat-command-reported = reported
chat-command-history-cleared = history cleared
chat-command-history-cleared-for-everyone = history cleared for everyone
chat-command-left = left
chat-command-deleted = deleted
chat-command-saved-messages = saved messages
chat-command-not-a-person = not a person
chat-command-not-allowed-here = not allowed here
chat-command-only-for-you-here = only for you here

## inline-query

inline-query-article = Article
inline-query-gif = GIF
inline-query-photo = Photo
inline-query-video = Video
inline-query-sticker = Sticker
inline-query-file = File
inline-query-audio = Audio
inline-query-voice = Voice
inline-query-contact = Contact
inline-query-location = Location
inline-query-venue = Venue
inline-query-game = Game

## message

message-yesterday-format = Yesterday %H:%M
message-photo = Photo
message-video = Video
message-gif = GIF
message-audio = Audio
message-voice-message = Voice message
message-video-message = Video message
message-sticker = Sticker
message-file = File
message-photos = Photos
message-videos = Videos
message-files = Files
message-links = Links
message-music = Music
message-voice = Voice
message-gifs = GIFs
message-empty = {"["}Empty]
message-attachment = Attachment
message-self-destructing-photo = Self-destructing photo: open it in Telegram on your phone
message-self-destructing-video = Self-destructing video: open it in Telegram on your phone
message-self-destructing-video-message = Self-destructing video message: open it in Telegram on your phone
message-self-destructing-voice-message = Self-destructing voice message: open it in Telegram on your phone
message-self-destructing-file = Self-destructing file: open it in Telegram on your phone
message-self-destructed = Self-destructed media
message-video-chat-started = 📹 Video chat started
message-video-chat-scheduled = 📹 Video chat scheduled for { $time }
message-invited-to-video-chat = 📹 Invited to video chat

## notification-settings

notification-settings-private-chats = Private chats
notification-settings-groups = Groups
notification-settings-channels = Channels
notification-settings-notifications = Notifications
notification-settings-message-preview = Message preview
notification-settings-mentions-and-replies = Mentions and replies
notification-settings-pinned-messages = Pinned messages

## privacy

privacy-last-seen-online = Last seen & online
privacy-phone-number = Phone number
privacy-find-me-by-number = Find me by number
privacy-profile-photo = Profile photo
privacy-bio = Bio
privacy-birthday = Birthday
privacy-link-in-forwards = Link in forwards
privacy-calls = Calls
privacy-invites-to-groups = Invites to groups
privacy-everybody = Everybody
privacy-my-contacts = My contacts
privacy-nobody = Nobody

## profile

profile-about = About
profile-bio = Bio
profile-description = Description
profile-subscribers = Subscribers
profile-members = Members
profile-subscriber-count =
    { $count ->
        [one] { $count } subscriber
       *[other] { $count } subscribers
    }
profile-member-count =
    { $count ->
        [one] { $count } member
       *[other] { $count } members
    }
profile-status = Status
profile-last-seen = Last seen
profile-username = Username
profile-phone = Phone
profile-birthday = Birthday
profile-id = ID
profile-mobile = Mobile
profile-link = Link
profile-also = { $label }, also { $others }
profile-message = Message
profile-edit-info = Edit info
profile-leave = Leave
profile-once-more = Once more
profile-count-photos =
    { $count ->
        [one] { $count } photo
       *[other] { $count } photos
    }
profile-count-videos =
    { $count ->
        [one] { $count } video
       *[other] { $count } videos
    }
profile-count-files =
    { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
profile-count-links =
    { $count ->
        [one] { $count } shared link
       *[other] { $count } shared links
    }
profile-count-music =
    { $count ->
        [one] { $count } audio file
       *[other] { $count } audio files
    }
profile-count-voice =
    { $count ->
        [one] { $count } voice message
       *[other] { $count } voice messages
    }
profile-count-gifs =
    { $count ->
        [one] { $count } GIF
       *[other] { $count } GIFs
    }
status-online = online
status-recently = recently
status-within-a-week = within a week
status-within-a-month = within a month

## profile-edit

profile-edit-first-name = First name
profile-edit-last-name = Last name
profile-edit-bio = Bio
profile-edit-username = Username
profile-edit-first-name-empty = The first name can't be empty
profile-edit-too-long = { $field } has at most { $limit } characters
profile-edit-username-rules = A username has 5-32 letters, digits or _
profile-edit-username-taken = @{ $name } is taken
profile-edit-username-invalid = @{ $name } isn't a valid username
profile-edit-username-flood = Too many username changes, try again later
profile-edit-bio-too-long = The bio is too long
profile-edit-first-name-invalid = The first name isn't valid
profile-edit-last-name-invalid = The last name isn't valid
profile-edit-failed = Can't save the { $what }: { $error }
profile-edit-the-name = name
profile-edit-the-bio = bio
profile-edit-the-username = username

## session

session-unknown-device = Unknown device
session-this-app = {" "}(this app)
session-new-unconfirmed = {" "}(new, unconfirmed)
session-waiting-for-password = {" "}(waiting for password)
session-a-new-device = a new device
session-new-sign-in = New sign-in on { $device }
session-new-sign-in-from = New sign-in on { $device } from { $location }

## sticker

sticker-recent = Recent

## transfer

transfer-downloading = downloading
transfer-paused = paused
transfer-done = { $size } · done
transfer-cancelled = cancelled
transfer-failed = failed: { $reason }

## client

client-not-a-bot = @{ $name } is not a bot
client-a-message = a message
client-a-file = a file
client-a-sticker = a sticker
client-no-reactions = reactions aren't available to you here

## store

store-online = Online
store-last-seen = Last seen { $when }
store-someone = Someone
store-user = User { $id }
store-hidden-user = Hidden user
store-channel = Channel { $id }
store-owner = owner
store-admin = admin

## ttl

ttl-mute-1h = Mute for 1 hour
ttl-mute-8h = Mute for 8 hours
ttl-mute-2d = Mute for 2 days
ttl-mute-forever = Mute forever
ttl-mute-unmute = Unmute
ttl-auto-delete-off = Off
ttl-auto-delete-1d = 1 day
ttl-auto-delete-1w = 1 week
ttl-auto-delete-1m = 1 month
ttl-account-1m = 1 month
ttl-account-3m = 3 months
ttl-account-6m = 6 months
ttl-account-12m = 12 months
ttl-account-18m = 18 months
ttl-account-24m = 24 months
