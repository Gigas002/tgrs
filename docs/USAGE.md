# Using tgrs

How to run `tgrs`, move around, read and write messages, and configure it. For installing and building, see the [README](../README.md).

## Running

`tgrs` ships four frontends sharing one configuration and database:

| Binary         | Interface                          |
| -------------- | ---------------------------------- |
| `tgrs-ratatui` | Terminal UI (Ratatui)              |
| `tgrs-rune`    | Desktop GUI (Rune, 1st-class)      |
| `tgrs-gpui`    | Desktop GUI (GPUI)                 |
| `tgrs-xilem`   | Desktop GUI (Xilem)                |

Each binary accepts the same core commands:

| Command               | Description                                              |
| --------------------- | -------------------------------------------------------- |
| `<binary>`            | Open the client (logs in first if needed).               |
| `<binary> --demo`     | Open the client over sample chats, without Telegram.     |
| `<binary> logout`     | Log out of Telegram and remove the database key.         |

Global options: `--config`, `--theme`, `--log-dir`, `--log-level`, `-v`/`-q` (`tgrs-ratatui` also accepts `--keymap`).

In `tgrs-ratatui`, the first time logs in on the terminal. Enter your phone number with its country calling code to get a login code, or `qr` to log in with a QR code: on a phone logged in to Telegram, open Settings > Devices > Link Desktop Device and scan the code shown (a new one is shown when it expires). A cloud password, if set, is asked for next. The graphical frontends (`tgrs-rune`, `tgrs-gpui`, `tgrs-xilem`) present an interactive sign-in screen with QR code, country picker, verification code, and 2FA password entry. Passkeys aren't supported: Telegram only accepts them from its own apps.

Chats are only read and messages only sent interactively from the UI: there is no non-interactive scripting interface to the account.

## Navigation

Like [concord](https://github.com/chojs23/concord): `left`/`right` move between the chat list, the chat and the prompt, `up`/`down` select inside a pane, and `i` in the chat starts writing (`esc` goes back to the chat). A pane always has the focus, the chat list when `tgrs` starts; `esc` closes a popup or leaves the prompt.

| Key                         | Action                                           |
| --------------------------- | ------------------------------------------------ |
| `alt+1` / `alt+2` / `alt+3` | Focus the chat list, the chat, the prompt.       |
| `alt+right` / `alt+left`    | Make the focused pane wider / narrower.          |
| `alt+up` / `alt+down`       | Make the focused pane taller / shorter.          |
| `space`                     | Open the [leader menu](#leader-menu).            |
| `alt+f1`                    | List every key.                                  |

### Leader menu

`space` opens the leader menu, which lists what comes next. Press an entry's key, or move to it with `up`/`down` (or the mouse wheel, or a click) and press `enter` (or click it again). Its entries are the `[leader_menu]` section of `keymap.toml`.

| Key     | Action                                       |
| ------- | -------------------------------------------- |
| `1`     | Hide or show the chat list.                  |
| `2`     | Hide or show the topic list.                 |
| `3`     | Hide or show the archive.                    |
| `a`     | Actions of the selected message.             |
| `space` | Search chats.                                |
| `/`     | Search the messages of the open chat.        |
| `g`     | Search the messages of every chat.           |
| `@`     | Go to the next unread mention.               |
| `0`     | Saved Messages.                              |
| `p`     | Pinned messages.                             |
| `u`     | Upload a file, captioned by the prompt.      |
| `s`     | Send an emoji, a sticker or a GIF.           |
| `c`     | Actions of the open chat.                    |
| `i`     | Profile of the open chat.                    |
| `m`     | Your own profile.                            |
| `e`     | [Edit your profile](#editing-your-profile).  |
| `d`     | [Active sessions](#active-sessions).         |
| `t`     | [Downloads](#downloads).                     |
| `S`     | [Storage and cache](#storage-and-cache).     |
| `N`     | [Notification settings](#notifications).     |
| `P`     | [Privacy settings](#privacy).                |
| `n`     | Open a chat by username.                     |
| `b`     | [Blocked users](#blocking-and-reporting).    |
| `?`     | List every key.                              |

## Chats

### Topics

Groups with topics (forums) open into a topic list, a pane right of the chat list: `enter` on a topic shows its messages in the chat, and messages you send go to that topic. The topic list resizes like the other panes, `alt+t` focuses it and `alt+m` hides or shows it.

### Archive

Archived chats are behind the `📦 Archived chats` row at the top of the chat list, which names them and counts the unread ones: `enter` on it opens the archive, a pane right of the chat list, and `enter` there opens an archived chat. Opening a chat from the chat list closes the archive again; `alt+a` focuses it and `alt+b` hides or shows it.

### Chat actions

In the chat list and the archive, these keys act on the selected chat (leader `c` opens the actions of the open chat):

| Key | Action                                                                                         |
| --- | ---------------------------------------------------------------------------------------------- |
| `a` | List the chat's actions with their keys.                                                       |
| `m` | Mute or unmute.                                                                                |
| `A` | Archive or unarchive.                                                                          |
| `P` | Pin or unpin.                                                                                  |
| `K` / `J` | Move a pinned chat up / down among the pinned chats (also `shift+up` / `shift+down`).    |
| `u` | Mark as read or unread.                                                                        |
| `B` | Block or unblock the person or bot of a private chat.                                          |
| `!` | [Report](#blocking-and-reporting) the chat.                                                    |
| `D` | Leave a group or channel, or delete any other chat; press `D` again or `enter` to confirm.     |
| `X` | Clear the chat's history for you, keeping the chat; press `X` again or `enter` to confirm.      |
| `i` | Show the chat's [profile](#profiles).                                                          |
| `n` | [Open a chat by username](#opening-a-chat-by-username).                                        |

The actions list (`a`) also has **clear history for everyone**, which deletes the messages for everyone in the chat, where Telegram allows it (private chats, and groups you run); it asks for confirmation too, and has no key unless you bind `clear_chat_history_for_everyone`. Actions that don't apply to the chat aren't listed; pressing the key of one says why.

### Profiles

`i` in the chat list or the archive shows the selected chat's profile, leader `i` the open chat's and leader `m` your own:

- a person or bot: name, usernames, phone number, bio, birthday, last seen and ID;
- a group or channel: usernames, description and member count.

The bio or description is loaded from Telegram when the profile opens. `j`/`k` move through its buttons and members, `enter` picks one and `tab`/`shift+tab` switch between the kinds of media shared in the chat; `esc`, `q` or `i` close it. In your own profile, `e` [edits it](#editing-your-profile).

### Editing your profile

Leader `e` (or `e` in your own profile) edits your first and last name, bio and username. `tab`/`shift+tab` (or `down`/`up`, or a click) move between the fields, `enter` saves what changed and `esc` closes without saving. Your bio may take a moment to load; what you typed meanwhile stays. The first name can't be empty, and a username has 5 to 32 Latin letters, digits and underscores, starting with a letter; leave the username empty to remove it. Only your editable username can be changed, not collectible ones. If Telegram refuses a change, for example a taken username or a bio that's too long, the popup says why and moves to that field.

### Active sessions

Leader `d` lists the devices and apps logged in to your account, in Telegram's order with tgrs's own session first: each shows the app and its version, the device and system, where it logged in from and when it was last active. `j`/`k` move, `D` (or `delete`, or `enter`) logs the highlighted session out and `T` logs out every session but tgrs's; both ask for the same key a second time, as the row then says. Moving on takes it back. tgrs's own session is ended with `tgrs logout` instead. A new sign-in that hasn't been confirmed yet is marked `new, unconfirmed`: `c` confirms it as yours, or log it out if it isn't.

When someone logs in to your account and the login is still unconfirmed, the status bar warns about it, naming the device and place, e.g. `New sign-in on Pixel 8 from Berlin, Germany. Not you? Review sessions with space d.`

### Blocking and reporting

`B` in the chat list or the archive blocks the person or bot of the selected private chat, or unblocks them; leader `b` lists everyone you've blocked, and `u` or `enter` there unblocks the highlighted one.

`!` reports the selected chat, or in the chat the selected message, to Telegram's moderators. Telegram asks for a reason, sometimes narrowing it down over a few lists (`1`-`9` pick directly, `j`/`k` or the arrows move, `enter` picks), and then maybe for details, which you type and send with `enter`. `esc` stops at any point without reporting. Some chats can only be reported along with their messages: report one of the messages instead.

### Opening a chat by username

`n` in the chat list or the archive (leader `n` elsewhere) asks for a public username. Type `@name` or `name`, or paste a `t.me/name` link, and `enter` opens the person's, bot's, group's or channel's chat, even if it isn't in your chat list yet. An unknown or invalid username is reported in the popup; `esc` closes it.

## Messages

In the prompt, `enter` sends; `alt+enter` or `ctrl+j` start a new line (also `shift+enter` in terminals with the kitty keyboard protocol, e.g. kitty, foot, WezTerm, Ghostty).

### Drafts

What you write and don't send stays with its chat (or forum topic) as a draft, kept by Telegram and shared with your other devices: switching chats saves it and brings back the next chat's, and so does leaving the prompt. In the chat and topic lists, a chat with a draft shows `Draft:` and its text instead of its last message. A draft written on another device appears in the prompt unless you've changed the text here since. Editing a message doesn't touch the draft: once the edit is sent or cancelled, the draft comes back. Cancelling a reply keeps what you wrote.

`alt+s` opens the picker on your stickers: the recent ones and the installed sets as tabs (`tab`/`shift+tab`) over a grid (arrows or `h`/`j`/`k`/`l`), drawn as images with the `media-preview` feature and as their emoji otherwise. `space` goes on to GIFs and emoji. `enter` sends the selected sticker, as a reply when you're replying, writes the selected emoji in the prompt, or starts a GIF search there.

### Inline bots

`@bot words` in the prompt asks an inline bot, for example `@gif cats`. Its answers are listed over the prompt: `up`/`down` move, `enter` sends the highlighted one and `esc` closes the list.

### Message actions

Select a message in the chat (`up`/`down`) and press a key, or `enter` for the actions menu, which lists the actions that apply, with their keys. In the menu, press an action's key, or move to it with `up`/`down` (or the mouse wheel, or a click) and press `enter` (or click it again); a click outside closes it, like in the other menus. The keys follow [concord](https://github.com/chojs23/concord)'s:

| Key | Action                                                                                             |
| --- | -------------------------------------------------------------------------------------------------- |
| `y` | Copy the text.                                                                                     |
| `r` | React: pick an emoji the chat allows; picking one of yours removes it. `1`-`9` pick directly.    |
| `R` | Reply.                                                                                             |
| `e` | Edit your message, or the caption of your photo, video, file or other media.                       |
| `E` | Edit your message (or caption) in your editor.                                                     |
| `d` | Delete your message for everyone (`D`: only for you).                                              |
| `o` | Open a link of the message in the browser, picked from a list when there are several.              |
| `x` | Open the media (photo, video, GIF, audio, voice message, sticker or file) via `xdg-open`.          |
| `s` | Download the media or file (archives, documents, ...) to `app.download_dir`.                       |
| `g` | Go to the message it replies to.                                                                   |
| `P` | Pin or unpin the message for everyone.                                                             |
| `L` | Copy the message's link (supergroups and channels).                                                |
| `!` | Report the message to Telegram's moderators (not your own).                                        |
| `f` | [Forward](#forwarding) the message to another chat.                                                |

`v` marks the message, or unmarks it, to act on several at once: `y`, `f`, `d` and `D` then take all the marked ones, and `esc` unmarks them. The prompt's title counts them.

Reactions are shown under their messages, yours highlighted, and pinned messages get a 📌.

### Forwarding

`f` on a selected message (or "forward message" in its actions menu) asks where to send it: type part of a chat's name to narrow your chats and archived chats down, best match first, move with `up`/`down` (or `ctrl+p`/`ctrl+n`, or a click) and press `enter` to forward. `tab` toggles **Hide sender name**, which sends a copy as your own message instead of a "Forwarded from" one. Forwarding to a forum goes to its General topic. Messages from chats that protect their content can't be forwarded, and the menu leaves the action out for them. The status bar says where the message went, or why Telegram refused, e.g. when you can't write in that chat.

### Media and files

To send a file, press `alt+u` (leader `u`) and pick it in your desktop's file dialog (several at once if you like). tgrs then asks how to send it, like Telegram's apps: as **photos**, compressed by Telegram and shown in the chat, or as **files**, keeping their full quality. The text in the prompt becomes the caption, which you can still edit there; `up`/`down` and `enter` take a choice, or `alt+p` and `alt+f` directly. The files are a reply if you were replying, and the prompt is cleared. `esc` sends nothing and leaves the prompt as it was. Only images (JPEG, PNG or WebP, and JPEG XL with the `jxl` feature) are sent as photos. Telegram doesn't take JPEG XL as a photo, so tgrs sends a JPEG of it, like Telegram Desktop: the first frame, transparency over white, scaled down to 2560 pixels on the long side, with the image's color profile; if the file can't be decoded, it's sent as a file and the status bar says why. Other files go as files either way, and since an album can't mix photos and files, the photos come first in albums of their own, each of up to 10 files (split evenly, so 11 files are albums of 6 and 5).

The dialog comes from the XDG desktop portal (GNOME, KDE, COSMIC, wlroots and others each show their own); without one, for example on a bare TTY, or with `app.file_chooser = "builtin"`, tgrs shows its built-in explorer instead. There, `a` attaches the highlighted file and keeps the explorer open to pick more; `enter` then goes on with the attached files and the highlighted one.

`e` on one of your media messages edits its caption; send it empty to remove the caption. Stickers and round videos have none. If Telegram refuses an upload or an edit, the status bar says why.

You can also drop files on the terminal window: most terminals paste the paths of dropped files, and a paste that is only paths of existing files (quoted, with escaped spaces or as `file://` URIs) asks how to send them instead of typing them; `esc` then turns them back into the pasted text, for when you meant to paste a path. While a message is edited, paths are pasted as text. Dropping needs `app.paste_support`, which is on by default. `alt+v` sends what's on the clipboard the same way: files copied in a file manager, or an image, e.g. a screenshot, saved in the format it was copied in (PNG, JPEG, WebP, JPEG XL or GIF, in that order of preference when several are offered). The compositor has to have the data-control protocol, as Hyprland, niri, KWin, sway and COSMIC do; GNOME doesn't.

`alt+e` writes the prompt's text in your editor: a new message, a reply, an edit or a caption. tgrs hands the terminal over to the editor; save and quit, and the text is back in the prompt, still a reply or an edit, for `enter` to send. If the editor exits with an error (e.g. `:cq` in Vim), the text stays as it was. `E` on one of your messages does both at once: it starts editing the message and opens it in your editor. The editor is `app.editor` in `config.toml`, else `$EDITOR`, else `$VISUAL`, else `vi`; `$EDITOR` comes before `$VISUAL` since the latter is often a graphical editor. A graphical editor must wait until the file is closed, e.g. `code --wait`.

`alt+q` sends the next message without sound: it arrives silently for the people in the chat, like Telegram's "Send without sound". The prompt's title shows `🔕 without sound` until you send it (text, files, an album or a sticker), then the following message has sound again; `alt+q` once more turns it off before sending.

`tgrs` doesn't play videos, songs and voice messages itself: your default applications open them. Stickers and GIFs move in the graphical frontends while their window is active, unless `[media] autoplay` in `config.toml` is off; GIFs and video stickers need the program `ffmpeg` for it. With `media-preview`, images (and the thumbnails of videos, GIFs and files) are previewed under their messages. Files are fetched from Telegram first when needed; progress and errors are shown in the status bar.

- Downloads are listed by leader `t`, see [Downloads](#downloads).
- Downloads never overwrite: `file.zip` becomes `file (1).zip`.
- Programs and scripts (`.sh`, `.desktop`, `.AppImage`, `.jar`, ...) are never opened, only downloaded.
- Only web, e-mail, phone and `tg:` links are opened; others, like `file:` links, are refused.

### Downloads

Leader `t` lists the files you've downloaded with `s` or opened with `x` since tgrs started, latest first, with their progress: `⬇` downloading, `⏸` paused, `✓` done, `✗` cancelled or failed. `p` pauses a download, keeping what was downloaded, and resumes a paused (or failed) one from where it stopped; once done, it's opened or saved as you first asked, even if you've switched chats. `x` cancels a download and deletes what was downloaded of it, `enter` opens a finished file and `c` clears finished downloads from the list. Image previews in the chat aren't listed. In the GUIs a theme with `[chat] loading = "ring"` (as `base = "tdesktop"` has) shows the progress on the file in its message, too, and a press on it cancels the download.

### Notifications

New messages show desktop notifications (with the `notifications` feature), except for the open chat. Which chats notify is Telegram's own setting, saved on the server for every device: leader `N` lists the open chat's settings first, then the defaults of private chats, groups and channels. `enter` (or `space`) changes the highlighted one:

- **Notifications**: off mutes them.
- **Message preview**: the message text in notifications.
- **Mentions and replies** (groups): notify even when muted.
- **Pinned messages** (groups, channels): notify about new pins.

A chat's own options cycle between `default` (its kind's setting), on and off. `m` in the chat list still mutes or unmutes a chat.

What tgrs does with a notification is set in `config.toml`:

```toml
[notifications]
enabled = true
show_preview = true                # false hides every message text
sound = "message-new-instant"      # a freedesktop sound name; silent messages never play it
quiet_hours = "23:00-07:00"        # no notifications then, in local time
open_on_click = true               # clicking a notification opens its chat
unread_in_title = false            # "tgrs (3)" in the terminal's title
```

Clicking needs a notification server that supports actions, and the window title needs a terminal that lets programs set it. tgrs can't bring its terminal to the front, so it opens the chat in the background.

### Privacy

Leader `P` lists your privacy settings, saved by Telegram for every device: who sees your last seen time, phone number, profile photo, bio, birthday and the link to your account in forwarded messages, and who can call you, invite you to groups or find you by your number. `enter` (or `space`) moves the highlighted setting to its next audience: Everybody, My contacts, Nobody. People and groups made exceptions in other apps are kept and counted, e.g. `My contacts (+2, −1)`.

With a private chat open, `a` always shares the highlighted setting with that person, `n` never does and `r` makes them follow the audience again.

The last row is **Show read date**: whether people see when you read their messages in private chats. Hiding it hides theirs from you too, unless you have Telegram Premium.

The open chat's title shows what others are doing in it instead of their status: `typing…`, `Ferris is typing…`, `Ada is sending a file…`. In a forum, only the open topic's are shown.

Online and typing status follow Telegram's API terms (section 1.4) and cannot be hidden locally; use Telegram's own privacy settings above (leader `P`) to control who can see your last seen and online status.

### Storage and cache

Leader `S` shows how much disk space Telegram takes: downloaded and cached files, the backend database and logs, then the 10 chats with the most files, biggest first. `C` deletes every cached file and `D` (or `delete`) the highlighted chat's; each asks for a second press. Messages stay, and files are downloaded again when needed. Files saved to `app.download_dir` are copies and aren't touched.

The `[media]` section of `config.toml` sets what's downloaded on its own:

```toml
[media]
auto_download_previews = true  # load chat previews without being asked
max_preview_size_mb = 0        # skip bigger previews; 0 for no limit
autoplay = true                # stickers and GIFs move by themselves in the graphical frontends
cache_max_size_mb = 0          # trim the cache to this size at startup; 0 keeps it
cache_max_age_days = 0         # delete files unused this long at startup; 0 keeps them
```

Previews already downloaded always show. Files are only downloaded otherwise when you open (`x`) or save (`s`) them. Traffic limits and photo/video quality aren't configurable.

## Configuration

`tgrs` works without any config file: defaults are bundled in the binary. Files are looked up in XDG directories:

| What                                       | Location                                                                       |
| ------------------------------------------ | ------------------------------------------------------------------------------ |
| `config.toml`, `keymap.toml`, `theme.toml` | `$XDG_CONFIG_HOME/tgrs` (`~/.config/tgrs`), or `--config` / `--keymap` / `--theme` |
| Database, files                            | `$XDG_DATA_HOME/tgrs/grammers` (`~/.local/share/tgrs/grammers`), or `tgrs/tdlib` with TDLib |
| Logs (and TDLib's own when enabled)        | `$XDG_STATE_HOME/tgrs` (`~/.local/state/tgrs`)                                   |
| Database key                               | the system keychain, service `tgrs` (see `[credentials]`)                       |
| Downloads                                  | `app.download_dir`, default `$XDG_DOWNLOAD_DIR` or `~/Downloads`               |

`tgrs` talks to Telegram through its own engine, `grammers`. TDLib is the backup: `backend = "tdlib"` under `[telegram]`, in a build with the feature `tdlib` ([README](../README.md#build-features)). Each keeps its own database, so changing the backend means signing in again. Run `tgrs logout` before changing it, or end the old session later in the list of active sessions.

On Windows the XDG variables work too; without them, the configuration is in `%APPDATA%\tgrs`, the database and the logs in `%LOCALAPPDATA%\tgrs`, and downloads in `%USERPROFILE%\Downloads`.

The TUI gets no pastes from the terminal on Windows, only keys: files dropped on the window are typed as their paths, and a line break in a pasted text counts as `enter`, which sends the message. `alt+v` still sends files and images from the clipboard. For `alt+e`, set `app.editor` (e.g. `notepad`), as `vi` is seldom there.

Settings are resolved as `CLI > config.toml > defaults`; tgrs reads no environment variables of its own, besides `$EDITOR` and `$VISUAL` for the editor. They are only changed by editing the files: `tgrs` never writes to them and has no settings UI. A file passed with `--config`, `--keymap` or `--theme` must exist.

To customize, copy the files you want to change from [`examples/`](../examples/) into the config directory; missing files keep their defaults.

### Keybindings

User keybindings in `keymap.toml` are merged over the defaults: binding a command replaces its default keys, and every other default stays. Each section applies to one part of the UI (`[chat_list]`, `[chat]`, `[prompt]`, `[leader_menu]`, ...); [`examples/keymap.toml`](../examples/keymap.toml) lists every default binding and command.

### Theme

`theme.toml` is the look and the layout of every frontend. [`examples/theme.toml`](../examples/theme.toml) lists every entry with its default; an invalid one is skipped with a warning in the log. Copy a whole theme to `theme.toml`, or name its file with `--theme`. Every frontend applies the file within a second of saving it and says so in the status bar; one that isn't valid TOML changes nothing. Themes can also override icons from a directory (`[icons] dir = "./icons"`), place up to 16 click-through static or animated overlays behind or above panes (`[[decorations]]` in the graphical frontends), and ship WAV/OGG/FLAC/MP3 sound packs (`[sounds]`, active when built with `--features theme-sounds`, suppressing the OS notification daemon sound when `receive`/`mention` is overridden).

`base = "tdesktop"`, on the first line, starts from a look closer to Telegram Desktop's instead of tgrs's own ([`assets/themes/tdesktop.toml`](../assets/themes/tdesktop.toml)). Both are made of the same entries, so everything the file sets after it goes over the base: take all of a look, or only parts. That base has no folders beside the chats, as Telegram Desktop has none until you make some; this brings those of tgrs back:

```toml
base = "tdesktop"

[panels.folders]
visible = true

[panels.chats]
left = []
```

The graphical frontends have the colors of Telegram Desktop's Night theme until it says otherwise:

```toml
[palette]
mauve = "#cba6f7"

[colors]
"accent.primary" = "mauve"
"surface.window" = "#1e1e2e"

[fonts]
family = "Inter"
size = 15

[chat]
compact = true
bubble_tails = true
group_window_secs = 600

[panels.chats]
size = 340
topics_avatar_strip = true

[panels.info]
mode = "modal"     # or "panel" to open every overlay in the side column

[panels.status]
style = "toast"    # or "bar" for a full-width status bar
```

In the graphical frontends, signing in walks through Welcome, QR code or phone number (with a
searchable country picker and formatting), verification code (with SMS resend), and two-step
password; without a network it goes on as soon as there is one. `[sign_in]`, `[forms]` and
`[qr]` of `theme.toml` say how these screens look, part by part, and `[motion]` how they
move; Settings is grouped into categories with back navigation; and right-clicking the Send
button offers **Send without sound**.

The desktop draws the frame of their window. With `[window] frame = "own"`, a part of
`base = "tdesktop"`, tgrs draws it as Telegram Desktop does: drag the bar at the top to move the
window, click it twice to maximize, and drag the edges to size it.

`Ctrl` and a click on a message select it, as **Select** in its menu does. While messages are
selected, a click on another one, also on its text or its picture, selects that as well or takes
it back, an album as a whole; `Ctrl+C` copies their texts, and `Esc` ends it.

The terminal's sections are `[ui]` (borders, sizes and bars) and `[highlight]` (colors); `[panels]` moves and hides its chat list, composer and status bar too. Without a theme, `tgrs-ratatui` follows your terminal's colors: text uses the terminal's default foreground and background, accents use its ANSI palette, and secondary text is dimmed rather than given a fixed color. To change a color, set a Highlight Group, like Vim's:

```toml
[highlight.FocusBorder]
foreground = "light_magenta"

[highlight.SelectedRow]
background = "#303030"

[ui.border]
default = "rounded"
```

A group inherits the fields it doesn't set from the group it links to, so changing `Muted` changes timestamps, hints and previews together.

The title bar and the status bar show what `[ui.title_bar]` and `[ui.status_bar]` list, also buttons of your own:

```toml
[buttons.archive]
text = "Archive"
action = "toggle_archive"

[ui.title_bar]
left = ["chat"]
right = ["unread", "archive"]
```

## Resetting and uninstalling

To reset or uninstall, remove the directories listed under [Configuration](#configuration) yourself, and the database key with `secret-tool clear service tgrs`.
