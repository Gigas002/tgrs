# Change Log
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](http://keepachangelog.com/) and this project adheres to [Semantic Versioning](http://semver.org/).

## [Unreleased]

### Added

- **`base = "tdesktop"` in `theme.toml`: Telegram Desktop's look for signing in and for the main window (`#81`–`#105`), in all three graphical frontends.** The look of 0.5.0 stays the default. Both are made of the same entries, so they can be mixed, and changed while tgrs runs; [`examples/theme.toml`](examples/theme.toml) lists them all:
  - `[sign_in]`: a card or the whole window (`layout`, `width`), a `cover` with tgrs's mark or your own `logo`, the calling code in its own field (`phone`), the countries in a box (`countries`), a cell for each digit of the code (`code`), `wide_buttons`, `numbered_steps`, `settings` before signing in, and `start_at_once` to choose how to sign in before there is a connection.
  - `[forms]`: fields with a line under them, and the size of what is typed. `[qr]`: tgrs's mark in the middle, size, margin and corners of every QR code.
  - `[chat]`: the time on the last line of a message, tails, names only in groups, how days are written, reactions as pills, moving dots over spoilers, pictures from edge to edge of their bubble, files as a circle with the title of a song or the waveform of a voice message, and those of an album under each other, stickers, video messages and a few emoji without a bubble, the buttons of bots, the round buttons over the messages, and the colors of selected messages with the buttons for them. Albums are laid out by the rules of Telegram Desktop (`albums`), a ring shows how much of a file is loaded, and a press on it stops that (`loading`), the time on a picture can be seen only under the pointer (`picture_time`), pictures that aren't loaded yet are blurred (`previews`), and buttons beside a message forward it, reply to it and react to it (`beside`).
  - `[chat_list]`: what kind of chat it is, who wrote last, a small picture of what they sent, the archive over the chats.
  - `[panels]`, `[menus]` and `[buttons]`: the bars of a chat, pinned messages, folders, horizontal `[panels.chats]` (`side = "top" | "bottom"` across `tgrs-rune`, `tgrs-gpui`, and `tgrs-xilem`), Settings with one line for each entry, a profile in sections with the counts of its shared media, the main menu from the edge of the window, an icon for each entry of a menu, and when a button is there. `[menus]` also lists the entries of each menu in their order, in tgrs's words or in those of Telegram Desktop, puts the reactions in a strip over the menu of a message, lets "Forward" and "Delete" concern all of an album, and asks in a box over the window before something is deleted, left or pinned.
  - `[icons]`: another picture for each icon, tgrs's or an SVG of your own, directory drop-in packs (`dir = "./icons"`), and how thick their lines are.
  - `[[decorations]]`: up to 16 click-through static or animated overlays (`.png`, `.jpg`, `.webp`, `.gif`, `.tgs`, `.webm`, `.mp4`) behind or above `chat`, `chats`, `folders`, or `window` panes across `tgrs-rune`, `tgrs-gpui`, and `tgrs-xilem`, animated via `tgrs-app::player`.
  - `[sounds]` behind opt-in `--features theme-sounds` (enabled in release binaries): custom WAV/OGG/FLAC/MP3 sound packs (`dir` and/or per-event `receive`, `send`, `mention`, `click`, `"none"` to mute, and `volume`) played via `rodio` across all four frontends, suppressing OS notification daemon sound when `receive`/`mention` is overridden.
  - `[motion]`: how one page of signing in takes the place of another, how notices come and go, how the ring turns while tgrs waits, how the bar for selected messages, their marks and the round buttons of a chat come and go, and whether a press makes a wave in a button (`press`).
  - `[window]`: whether the desktop draws the frame of the window, or tgrs with a bar of its own (`frame`). `tgrs-rune` takes a change of it when it is started again.
  - Many more names for `[colors]`, `[sizes]` and `[fonts]`.
- `"system"` in `[fonts] fallback`, now in the default list, stands for any other font of the system: letters that none of the named fonts has, such as Japanese or mathematical ones, are no longer empty boxes (`#98`). A list without it has what was before.
- **Stickers and GIFs move in the graphical frontends**, in a chat and in the panel to choose them from. tgrs draws animated stickers (`.tgs`) itself; video stickers and most GIFs need the program `ffmpeg`, and are still pictures without it. `autoplay = false` under `[media]` in `config.toml` turns it off.
- A dot is at voice and video messages that nobody has played. Telegram isn't told that one was played in tgrs.
- The chat list shows up to three pictures of an album, and what all of it is.
- `tgrs-xilem` moves nothing when the desktop asks for less motion (Linux).
- Voice messages keep their waveform, for messages that arrive or are fetched from now on.
- While waiting for the code, the page tells when Telegram calls with one.
- Settings can be opened before signing in.
- `Enter` in the search for a country takes the first one that is found.
- **`tgrs-xilem` caught up with the other graphical frontends.** It draws emoji in color, photos of people and chats, albums, the buttons of bots, blocks of code with their colors and a copy button, quotes that fold, and what a text can go on with over the composer. Menus open at the pointer and emoji, stickers and GIFs at their button, panels are resized by dragging, round buttons over the messages lead to the newest one, to mentions and to reactions, and the menu of a message opens with the right button of the mouse, not with one on it.

### Changed

- The default look of `tgrs-gpui` and `tgrs-xilem` moved by some pixels to the sizes of `tgrs-rune`, so that a theme means the same in each of them. `tgrs-gpui` shows the reactions to choose from inside the menu of a message.
- Songs are called by their title and artist, and saved by the name of their file.
- GIFs aren't converted any more before they are shown: the folder `~/.cache/tgrs/gifs` isn't used and can be deleted.

### Fixed

- Starting without a network showed an error, and nothing happened when there was one. The graphical frontends now say that they wait for it, and go on by themselves (`#82`).
- After "Log out" nobody could sign in again until tgrs was started anew.
- A notice stayed until something else was to be told (`#96`), and lay over the field to write in.
- The QR codes of profiles couldn't be scanned.
- When the QR code to sign in with was renewed, tgrs left the start page for it, and forgot what was typed into the search for a country.
- A phone number that Telegram refused was gone, and after a QR code the error was shown beside the code instead of the number.
- Selecting an album selected one message of it, and "Delete" and "Forward" left the others out.
- Every chat with a new message went over the pinned ones, after a start the chats of the last time were over those of today, and a chat that was pinned in tgrs, or moved among the pinned ones, stayed where it was.
- Pictures of older messages, and of what an inline bot found, weren't loaded.
- A downloaded file was shown as one that isn't, and a cancelled download that was started again counted from where it had been.
- A message in a topic of a group was missing from it without a connection, once it had been edited.
- While messages were being selected, a press on a picture or a file opened it. It selects the message now, as one on the text does.
- In `tgrs-rune`, a message could show the blurred picture of one in another chat until its own was there, a long menu was cut by the edge of the window, and some emoji were drawn with a font of text.
- In `tgrs-gpui`, the button to the newest message came only after all loaded ones had been seen, tiny pictures had a dark edge, two quick presses on a reaction or a button answered the message, `❤` and `😂` had no color, and a high picture stood out of its place in an album.
- In `tgrs-xilem`, a click on a notice was lost for what is behind it, translucent icons weren't translucent, the memory grew a little with every message that was shown, the password was readable while it was typed, text left the card to sign in with, icons and QR codes were blurry on dense screens, and a press beside a box didn't close it.

## [0.5.0] - 2026-12-30

### Added

- **Milestone 5 — Feature-gated parity (`#49`–`#53`, `#75`; core features enabled by default, `tdesktop-theme` opt-in):**
  - `timed-ttl` (`#49`): timed mute durations (`1h`/`8h`/`2d`/`Forever`/`Unmute`), per-chat and global default auto-delete TTL timers, account self-destruct inactivity TTL, and outgoing message `Seen by` read-receipt participants across `tgrs-engine`, `tgrs-tdlib`, `tgrs-client`, and `tgrs-app`.
  - `contacts` (`#50`): searchable Telegram Contacts book modal (`Ctrl+J`), add/import/delete/share contacts, and incoming/outgoing shared contact cards.
  - `scheduled-messages` (`#51`): scheduled messages (exact date/time, relative `+15m`/`+2h`/`+1d`, and send-when-online), pending scheduled queue (`Send now` / `Delete`), and local Message Stash (`Ctrl+S` + restore drawer).
  - `bot-keyboards` (`#52`): inline keyboard buttons (`Callback` with `messages.getBotCallbackAnswer` toast/URL, `Url`, `CopyText`, `SwitchInline`), custom reply keyboards with one-time dismissal, and empty-bot-chat `/start` CTA rendered in `tgrs-rune` and `tgrs-gpui`.
  - `extended-profile` (`#53`): connected Telegram Login Widget websites (`WebSessions`), scannable `t.me` Profile QR codes, birthday / personal-channel / profile-accent-color editor, and screen-privacy phone number masking.
  - `tdesktop-theme` (`#75`): new pure-Rust workspace crate `tgrs-tdesktop-theme` (`.tdesktop-palette` parser/serializer with alias-cycle detection, bounded Store/Deflate ZIP `.tdesktop-theme` reader/writer with zip-bomb & CRC-32 guards, bidirectional `theme.toml` token converter) plus Telegram Cloud Themes (`getThemes`, `installTheme`, `createTheme`, `updateTheme`, `saveTheme`) and interactive Cloud Theme Editor.
- **Milestone 4 — 1:1 UI parity with Telegram Desktop (`#43`–`#48`):**
  - Interactive `4px` drag panel splitters (double-click to reset, `tdesktop` min/max bounds) and adaptive `<640px` single-column narrow-window layout with Back navigation (`tgrs-app`, `tgrs-rune`, `tgrs-gpui`).
  - Clickable inline entities (URL, email, phone, `@mention`, `#hashtag`, `/command`, formatted date), overlapping style merging, zero-dependency lexical syntax highlighting (`tgrs-core::syntax`, 15 languages) with per-block Copy buttons, and collapsible expandable blockquotes (`tgrs-rune`, `tgrs-gpui`, `tgrs-ratatui`).
  - Grouped media album collage mosaic layout (`2..=10` items folded into one bubble with per-tile click targets) and real circular incoming sender profile photo avatars across `tgrs-engine`, `tgrs-tdlib`, `tgrs-app`, `tgrs-rune`, `tgrs-gpui`, and `tgrs-ratatui`.
  - Quote-reply wire protocol (`TextQuote` / `quote_text` + `quote_offset`), forward options (`Drop media captions`, destination forum topics, optional composer comment), replace sent media (`edit_message_media`), Pin confirmation dialog (`Pin silently` / `Pin only for me`), and media context menu additions (`Copy image`, `Copy filename`, `Show in folder` on Linux & Windows).
  - In-chat search sender & date filters (`from:@user`, `after:`/`before:`/`on:YYYY-MM-DD`, quick date tabs), unread reactions counter + `♥` corner jump button, and official `tdesktop` shortcuts (`Ctrl+Tab`/`Ctrl+Shift+Tab` MRU history, `Ctrl+Alt+Home`/`End`, `Ctrl+Q`/`Ctrl+W`, `Ctrl+U`, `Ctrl+Shift+>`/`N`, context-aware `Ctrl+K`).
  - Headless composer autocomplete (`@mentions`, `#hashtags`, `/commands`, 100+ `:emoji:` shortcodes), WebPage link preview controls (`Disable`, `Above text`, `Small`), configurable `[app] send_with_ctrl_enter` setting, and `SendAsPrompt` media spoiler toggle + album item reorder.
- **One `theme.toml` for the look and the layout of all four frontends, applied within a second of saving it.** [`examples/theme.toml`](examples/theme.toml) lists every entry with its default; an entry that is wrong is skipped, and a file that isn't TOML changes nothing. The status bar says so either way.
  - In the graphical frontends: every color and size (`[palette]`, `[colors]`, `[sizes]`), the font family, size and weight of each element (`[fonts]`), the shape and colors of buttons, inputs, bubbles and other controls (`[controls]`), and a picture behind the messages (`[background]`, needs the `media-preview` feature).
  - The panels (`[panels]`) can be moved to another side, resized, put in another order and hidden, and list their buttons in order. `[buttons]` gives tgrs's buttons another icon or text, and adds your own, which run an action of tgrs, never a program.
  - `tgrs-ratatui` follows `[panels]` for its chat list, composer and status bar. `[ui.panes]` has its sizes, `[ui.title_bar]` and `[ui.status_bar]` list what is on the bars, clickable buttons included, and `[highlight]` takes the names of `[palette]`.
  - `--theme` names another file in every frontend.
- **Reworked multi-step sign-in across all three GUI frontends (`tgrs-gpui`, `tgrs-rune`, `tgrs-xilem`).** Walks through Welcome, QR code (with refresh and switch-to-phone), phone number entry with a searchable country picker and automatic formatting (`tgrs-core::countries`), verification code (with SMS resend), two-step cloud password (keeping the show-password toggle), registration, and back navigation at every step.
- **Reworked GUI UX across all three GUI frontends, reversible in `theme.toml`:**
  - Grouped message bubble corners and directional tails (`[chat] bubble_tails = true`, `group_window_secs = 600`), peer-colored reply headers, and two-line reply/edit composer banners.
  - Floating transient status toasts by default (`[panels.status] style = "toast"`, or `"bar"` for the full-width status bar) and right-click on the Send button for **Send without sound**.
  - Centered dimmed modal overlay layer for Settings, menus, search, and pickers while profiles stay in the third column (`[panels.info] mode = "modal"`, or `"panel"` to open every overlay beside the chat).
  - Compact avatar-only chat strip beside forum topics (`[panels.chats] topics_avatar_strip = true`).
  - Categorized Settings (`Privacy & security`, `Advanced`, plus profile, notifications, and shortcuts) with back navigation, and icons in pointer context menus.
- All frontends build on Windows (MSVC), with SQLite built in, and a release has a `.zip` of each: Windows' file dialog, clipboard (screenshots too), clickable toast notifications, and Credential Manager for the key of the session. See the README for the command.
- **Persistent connection-state banner** (`Waiting for network…`, `Connecting to proxy…`, `Connecting…`, `Updating…`) driven by both `tgrs-tdlib` and `tgrs-engine`, rendered in `tgrs-rune` and `tgrs-gpui`.
- **In-UI Log Out action in Settings** with 2-step confirmation (`Once more to confirm`) that signs out the active Telegram session, forgets the local database key, and returns to the sign-in screen.
- **`tgrs-ratatui` TUI message and composer polish**: block-glyph obscured spoilers toggled with `S` (or message actions), `Forwarded from <origin>` headers, compact link-preview lines, `[chat] group_window_secs` from `theme.toml`, interactive sponsored card actions (`O` to open CTA, `I` for disclosure info), and `Up` in an empty prompt to edit the last outgoing message.
- **Full `tgrs-engine` (`grammers`) ↔ `tgrs-tdlib` workflow parity and `cdn` feature**:
  - Delegated `tgrs-engine::scheduler::RequestScheduler` to `grammers_client::scheduler::RequestScheduler` (3-lane priority concurrency gating) and wired the `cdn` Cargo feature (enabled by default) for SHA-256 verified Telegram CDN downloads.
  - Decoded incoming Layer 238 message entities (UTF-16 emoji-safe) and parsed outgoing Telegram-flavor Markdown on sends, edits, and captions.
  - Sent multi-file albums via `messages.sendMultiMedia` (`send_groups` photo/file partitioning, original `DocumentAttributeFilename`, real MIME types) and honored `to.silent` across text, media, and inline bot sends.
  - Added per-list dialog pagination (>100 chats), upfront `BasicGroupRecord`/`SupergroupRecord` (`is_forum`, member count, active usernames), `birthdate`/`bot_description`/basic-group `members` in `load_profile`, and paginated forum topics with `last_message` & `draft`.
  - Implemented real sticker sets (`Recent` + installed packs + `InputMediaDocument` `send_sticker`), real chat-allowed & custom (`✨`)/paid (`⭐`) reactions with single-emoji unreact preserving other own reactions, and all 12 `InlineResultKind` variants with previews/GIFs.
  - Added per-chat `InputNotifyPeer` notification overrides (preserving existing fields, `None` reset, and `Mentions`/`PinnedMessages` toggles) and live `DesktopUpdate` sync for drafts, dialog pins/reordering, folder moves, peer blocks, chat titles, and forum topic pin/read/mute.

### Changed

- **Pinned `grammers` to `v0.13.0` (`d5a6a30`, MTProto Layer 238, PR #18–#20)**, inheriting auth-key regeneration, per-DC isolation, update-gap fixes, FakeTLS `ee` MTProto proxies, and faster file transfers; updated `tgrs-engine` to download files on dedicated file connections (`invoke_for_files`) and load/use Telegram CDN RSA PEM keys (`help.getCdnConfig`, `set_cdn_keys`, `invoke_in_cdn`, plus main-DC fallback) under `--features cdn`.
- **Removed `tgrs-egui` and `tgrs-egui-ui` from the workspace** (`eframe`, `egui`, `egui_extras`, `egui_kittest`, and direct `winit` removed). `tgrs-rune` is the 1st-class GUI frontend alongside `tgrs-gpui` and `tgrs-ratatui` (2nd-class) and `tgrs-xilem` (3rd-class).
- **`tgrs-gpui` polish**: file drag-and-drop (`ExternalPaths`) now works window-wide instead of only over the chat pane, and inline code spans now render at `[fonts.code]` size alongside body text.
- **Replaced bundled `assets/fonts/signs.ttf` with plain-text SVG icons.** Read receipts (`✓`/`✓✓`) and custom-emoji reaction badges (`✦`) now render from `assets/icons/check.svg`, `check_double.svg`, and `star.svg` across all three GUI frontends (`tgrs-ratatui` keeps terminal glyphs), removing the last binary font asset from `assets/`.
- **License switched from `MIT OR Apache-2.0` to GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`).** `LICENSE-MIT` and `LICENSE-APACHE` are replaced by [`LICENSE`](LICENSE), with upstream `tgt` copyright and MIT permission notices preserved in [`NOTICE`](NOTICE).
- **Breaking: the look's keys of `config.toml` are in `theme.toml` now.** The old ones are ignored, with a warning in the log that names the new one. `[gui]`: `font_family`, `fonts_fallback` and `font_size` are `family`, `fallback` and `size` of `[fonts]`; `sidebar_width` is `[panels.chats] size`; `show_avatars`, `compact_mode` and `inline_media_max_width` are `avatars`, `compact` and `media_max_width` of `[chat]`. `[tui]` and `[app]`: `show_status_bar` is `[panels.status] visible`, `show_title_bar` is `[ui.title_bar] visible`.
- **`grammers` is the default backend, in place of TDLib.** Whoever signed in through TDLib has to sign in again: each backend keeps its own database. Run `tgrs logout` before updating, or end the old session in the list of active sessions later. `grammers` has no secret chats, and tgrs doesn't start without a connection with it.
- TDLib is a backup that has to be built in: `--features tdlib`, and `backend = "tdlib"` under `[telegram]`. The default build needs no TDLib, and the published programs don't have it.
- The system keychain is opened with [`keyring`](https://github.com/open-source-cooperative/keyring-rs) (5.0 alpha, from git) in place of `keyring-core` and a store for each system. Saved keys stay valid.
- What only Linux has (clipboard, file dialog, opening files, directories, notifications) is a crate of its own, `tgrs-linux`, next to `tgrs-windows`; `tgrs-app` is a layer above both.
- A relative `XDG_CACHE_HOME` is ignored, as the other XDG directories are and the specification says.
- Unknown keys and sections in `config.toml` now log a warning naming the file and key/section and are skipped instead of being silently dropped or blocking startup, matching `theme.toml`.
- `tgrs-xilem` CLI now reports its command name as `tgrs-xilem` (was `tgrs-gui`), and all three GUI binaries return exit code `2` on invalid configuration (matching `tgrs-ratatui`).
- **Updated default Cargo features and release binary builds**: promoted `cdn`, `timed-ttl`, `contacts`, `scheduled-messages`, `bot-keyboards`, and `extended-profile` to `default` (all remain individually feature-gated), moved `jxl` to opt-in (off by default, saving ~2.6 MB on source builds), and updated `.github/workflows/deploy.yml` to build release binaries with all features except `tdlib` and `turso` (`--features jxl,tdesktop-theme`).

### Fixed

- Timestamps on Windows now display in the system's local time zone (`jiff` `tzdb-bundle-platform`) instead of UTC.
- With `grammers`, QR sign-in polling now uses the full 5-minute deadline instead of timing out prematurely, and refreshing a QR token no longer kicks the user off phone-number entry.
- The largest width of pictures in messages (`inline_media_max_width`, now `media_max_width`) works; it was read and ignored.
- `tgrs-xilem` no longer closes when it has to draw an emoji of a font made of pictures, such as Noto Color Emoji. Those emoji are empty boxes for now.
- Warnings are no longer printed over the screen of `tgrs-ratatui --demo`.
- **With `grammers`, content that must disappear does.** Telegram's API terms (§1.4) ask for it:
  - A photo, video, voice message or file with a self-destruct timer is no longer shown and kept like any other. The message says to open it in Telegram on your phone.
  - Deleted messages, and those whose auto-delete timer ran out, go from the chat, the database and the file cache, also when that happened while tgrs was closed.
  - The messages and files that 0.4.0 stored are deleted once, at the first start, for they may be such content. They are downloaded again as you open the chats.
- With `grammers`, new, edited and deleted messages, reactions, typing and what you read on another device arrive while tgrs runs, and notifications are shown. Before, they appeared only after a chat was opened again. What was missed while tgrs was closed is caught up at the start, without a notification for each.
- In `tgrs-gpui` and `tgrs-xilem`, a D-Bus message with a header field or a flag unknown to zbus 5 no longer ends that connection to the desktop's services (RUSTSEC-2026-0724).
- With `grammers`, privacy settings now fetch and save real server rules (`account.getPrivacy` / `account.setPrivacy`) for all nine categories with user/chat exceptions instead of silently sending `AllowAll`.
- With `grammers`, fixed five backend stubs and mismatches: multi-step chat/message reporting (`messages.report`), MTProto email verification during sign-in (`account.sendVerifyEmailCode` / `account.verifyEmail`), jumping to and clearing unread mentions (`messages.getUnreadMentions` / `messages.readMentions`), accurate forwarded-message status counts, and leaving basic groups (`messages.deleteChatUser`).
- `tgrs-tdlib` no longer advertises `secret_chats: true` while secret chats are disabled (`use_secret_chats = false`).
- `tgrs-ratatui` CLI sign-in now closes TDLib cleanly on stdin EOF or Ctrl+C instead of calling `std::process::exit` while TDLib's background threads are still active, eliminating the exit crash race (`SIGSEGV`/`SIGABRT`) under load.
- On Linux, quitting while the XDG Desktop Portal file chooser is open now invokes `org.freedesktop.portal.Request.Close` directly via `ashpd::zbus` instead of blocking inside `ashpd`'s high-level `send()`.
- With `grammers`, editing a media message's caption no longer clobbers `MessageContentType::Media` locally before server confirmation; pinned messages (>50) and blocked senders (>100, with group/channel title lookup) now paginate cleanly; and active sessions now populate `device_kind` and `is_password_pending`.
- **Audit 3 security, correctness, and performance hardening across all 18 crates:**
  - Hardened `tgrs-tdesktop-theme` `.tdesktop-palette` / `.tdesktop-theme` parsing and ZIP handling (16 MiB regular-file limit on `spawn_blocking`, atomic theme save, non-overwriting export, and iterative memoized alias resolution cutting 4,000-alias chain resolution from 1.584 s to 5.22 ms).
  - Hardened desktop platform and media paths: `tgrs-windows` URL scheme allowlist (`http`/`https`/`mailto`/`tel`/`tg`) and filename sanitization, `tgrs-linux` 64 MiB clipboard cap, pre-allocation JXL decode bounds, dangling-symlink-safe downloads, private `0700`/`0600` cache directories, regular-file & 64 MiB checks on `CopyImage`, FIFO-safe theme loading, and bounded `ffmpeg` thumbnailing (30 s timeout, `Stdio::null()`, 128-file LRU cache).
  - Fixed `tgrs-engine` CDN 128 KiB block alignment and per-file download serialization, preserved `reply_quote`/`link_preview`/`contact`/`reply_markup` across sends and DB restarts, hardened key rotation with rollback and Turso transaction locking, wiped all local DB/store/cache state on `log_out`, and fixed TL integer overflows, timed-mute expiry, `Reaction::CUSTOM`, `get_difference` updates, and `tgrs-tdlib` `Client::join` deadlock.
  - Fixed `tgrs-core` arithmetic/date panics and `Store` `sender_photo` lock-order inversion, `OrderedChat` `Ord`/`Eq` mismatch, and `replace_message` drops.
  - Fixed `tgrs-app` media caption clearing, session reset leaks on chat switch/logout, `Esc` modal overlay priority, `SendAsPrompt` photo checks, password spaces, UTF-8 autocomplete slicing, year display in `day_label`, and `Debug` secret redaction on auth/config structs.
  - Sanitized untrusted remote strings against ANSI/OSC/CSI terminal escape injection across `tgrs-ratatui` (messages, authors, titles, pins, sponsored cards, window title, auth errors, pasted text), removed the multi-key `todo!()` panic and EOF busy-loop, stopped clearing `stdout` on TUI exit, and guarded `u16` popup sizing overflows.
  - Wired `Ctrl+Q`/`Ctrl+W` quit in `tgrs-rune` and `tgrs-xilem`, wired `[app] send_with_ctrl_enter` across all 4 frontends, stopped duplicating fenced code blocks and expandable blockquotes in GUI message bubbles, rendered `ProfileQr` lines in monospace font, fixed GPUI `ElementId` overflows/collisions, autocomplete keys, splitter drag release, and UTF-8 `SelectableText` slicing, and guarded Rune negative-width/div-by-zero layouts.

### Security

- With `grammers`, `engine.db` now encrypts all cached `chats`, `users`, `topics`, `messages`, and `send_queue` payloads at rest using per-row AAD `ChaCha20-Poly1305` (with key rotation + `VACUUM`, in-memory decrypted offline search, and automatic in-place migration of v2 plaintext caches) across both `rusqlite` and `turso` backends.

## [0.4.0] - 2026-12-27

### Added

- **Telegram API terms compliance (`docs/COMPLIANCE.md`)**: added unofficial client disclosure and `recover@telegram.org` contact across `README.md` and all five sign-in screens (`tgrs-ratatui`, `tgrs-xilem`, `tgrs-gpui`, `tgrs-egui`, `tgrs-rune`); added default-on `sponsored-messages` Cargo feature displaying official Telegram sponsored messages with action buttons and "About" disclosure drawer in public channels (with README warning that disabling does not meet terms §3.3).
- **`tgrs-client` backend facade**: introduced a unified `Client`, `Requests`, `Files`, `Store`, and `BackendCapabilities` facade over backend-neutral domain records in `tgrs-core` (removing all `tdlib-rs` leakage outside `tgrs-tdlib`), with `[telegram] backend = "tdlib" | "grammers"` selection and optional `tdlib` (default) and `grammers` Cargo features.
- **`tgrs-engine` native Rust engine crate**: added keychain-backed `ChaCha20-Poly1305` auth-key encryption (`keyring_crypto`), a dedicated local database (`engine.db`, never touching TDLib files) on `rusqlite` (`sqlite` feature, system `libsqlite3`) plus optional experimental `turso` (`--features turso`), a single flood-wait-respecting `RequestScheduler`, chunked `FileManager` with resume/pause/cancel, magic-byte extension sniffing, and `FILE_REFERENCE_EXPIRED` auto-refresh, `UpdateApplier` with `pts` gap detection, live `GrammersTransport` + `EngineSessionAdapter` backed by our independent hardened `grammers` workspace (`crypto-bigint`, `zeroize`, HTTP/SOCKS5/MTProto proxies, `#![forbid(unsafe_code)]`) with full photo/avatar/GIF/sticker/document/link-preview media support and `auth.signUp` support, `FakeTransport`, `EngineClient` (deliberately omitting secret chats), and a sanitized JSONL replay verifier (`tgrs-engine::replay`) confirming chat-order and unread-count parity against TDLib store semantics including multi-hour offline gaps.
- **Decoupled `sqlite` / `turso` storage features**: decoupled `sqlite` (`rusqlite`) from `grammers` across `tgrs-client`, `tgrs-app`, and all five frontends so `grammers` + `turso` builds compile with zero `rusqlite`, `libsqlite3`, or `tdlib` dependencies and automatically open `EngineDb::open_turso`.

### Changed

- Upgraded `chacha20poly1305` and `sha2` to `0.11`, normalized workspace dependency specs to minimal semver, and centralized `base64` in `[workspace.dependencies]`.

### Fixed

- Preserved authentication error messages in the sign-in screen when re-prompting the same step after a backend error.
- Paced QR login polling (2 s interval, up to 5 minutes, no QR redraw flicker) and added automatic `-404` stale auth-key recovery in `tgrs-engine`.
- Persisted `home_dc_id` across restarts (including migrated accounts on DCs 1/3/4/5) and guarded rotated keychain-encrypted auth keys against plaintext overwrites.
- Attributed outgoing 1-on-1 DM messages to `my_user_id` (checking `m.out` when Telegram omits `from_id`) so sent messages no longer appear as incoming or unread.
- Honored Telegram's `Dialog::folder_id` in `get_dialogs` so archived pinned chats stay in the Archive list instead of appearing in the Main list.

### Removed

- **`[privacy] appear_online` and `send_typing` toggles**: removed client-side online-hiding and typing-suppression options to comply with Telegram API terms §1.4 (legacy keys in existing `config.toml` files are ignored safely; server-side privacy settings remain available).

### Security

- Redacted proxy passwords/MTProto secrets in `ProxyKind::fmt`, MTProto `auth_key` bytes and QR links in `AuthChallenge::fmt`, and zeroized `tgrs-engine` encryption keys and auth keys in memory (`zeroize`).
- Enforced owner-only Unix permissions (`0700`/`0600`) on `tgrs-engine` database and cached media files, bounded downloads to `MAX_DOWNLOAD_BYTES` (4 GiB), and enforced `can_be_forwarded` content protection locally in `tgrs-engine` (`CHAT_FORWARDS_RESTRICTED`).

## [0.3.0] - 2026-12-24

### Added

- **9-crate layered architecture under `crates/`**: split `libtgrs` into `tgrs-core` (pure domain model, rules, formatters, and open-chat message cache with zero `tdlib-rs` or IO dependencies) and `tgrs-tdlib` (conversion and client/store adapter layer wrapping `tdlib-rs`), and moved crate rules to `crates/README.md`.
- **`tgrs-app` shared crate**: extracted shared configuration (`config.toml`), settings resolution, XDG paths, logging, keychain credentials, XDG desktop portal integrations (`media` OpenURI, `file_chooser`), desktop notifications, JXL photo conversion, clipboard/attachment helpers, and the shared GUI live/demo session bridge (`tgrs_app::bridge`) so all frontends share one implementation.
- **`tgrs-xilem` & `tgrs-xilem-ui` (Xilem GUI)**: native graphical Telegram client built on Xilem `0.5` / Masonry `0.5` with atomic per-component design system modules, modular `screens/`, online presence indicators, Shared Media browser, native selectable/copyable message text, multi-select top action bar (`Forward`, `Copy`, `Delete`), searchable ForwardPicker with "hide sender name", clickable reaction pills, clickable reply/search/pinned jump-to-message, 6 folder filter tabs (`All`, `Unread`, `Personal`, `Groups`, `Channels`, `Archive`), and full TUI feature parity.
- **`tgrs-gpui` & `tgrs-gpui-ui` (GPUI Wayland GUI)**: Wayland-only GPUI `0.3` frontend with its own zero-domain-deps `tgrs-gpui-ui` design system crate (including `SelectableText` atom), modular `app/` and `screens/`, Telegram Desktop Night UX (virtualized chat list with avatars, online dots, and 6 folder filter tabs, forum topics sidebar, bottom-anchored timeline with floating scroll-to-bottom button, mouse-selectable & `Ctrl+C` copyable message text, multi-select copy/forward/delete, searchable ForwardPicker with "hide sender name", clickable reply/search/pinned jump-to-message, double-click quick reply, clickable reaction pills, `Ctrl+F`/`Ctrl+K`/`Esc` shortcuts, cursor-positioned right-click menus, floating stickers popover, `@` inline bots, in-app GIF playback, rich link previews, Chat Info quick actions, Shared Media browser, Edit Profile drawer, Report, and Shortcuts & Guide).
- **Unified `config.toml` `[tui]` and `[gui]` sections**: `tgrs-ratatui`, `tgrs-xilem`, and `tgrs-gpui` share `~/.config/tgrs/config.toml`. Added `[tui]` for terminal-specific options, `[gui]` for GUI options (`font_family` wired into GPUI & Xilem without bundling fonts, `font_size`, `window_width`, `window_height`, `sidebar_width`, `show_avatars`, `compact_mode`, `inline_media_max_width`), `[app].low_memory` for low-RAM operation, and `[telegram].system_version` + hardware/host-aware default `device_model`.
- **`tdesktop` UI & behavioral parity across GPUI, Xilem, and Ratatui**: audited official `tdesktop` source into `docs/TDESKTOP_UI_SPEC.md`, `assets/tokens/telegram-night.json` (W3C DTCG format), and a shared 6-board Penpot workspace (`ashpd`-only media open/save, no in-app media viewer). Added the 68px vertical Folders Rail, 44px Pinned Message Strip, Unread Messages divider, 33px incoming group avatars, Members list, `ForwardOrigin` headers, `ReplyReturnStack` (`↩` / `Ctrl+Click` `↓`), `MovePinnedChat`, TDLib `parseMarkdown` + GPUI formatting shortcuts (`Ctrl+B`, `Ctrl+I`, `Ctrl+Shift+X/M/P`), `Quote & Reply`, smart `Ctrl+V` non-text attachment paste, GPUI window drag-and-drop files (`ExternalPaths`), optional media captions in `SendAsPrompt`, rich formatted Telegram entities in `SelectableText` with click-to-reveal spoilers and `Copy code`, tabbed Emoji/Stickers/GIFs popover, `tdesktop` keyboard shortcuts (`Alt+Up/Down`, `Ctrl+PgUp/PgDn`, `Ctrl+Shift+Up/Down`, `Ctrl+0..9`, `Ctrl+R`, `Up` to edit last), cross-chat global message search, real unread-mention (`@`) jump, and Ratatui folder filter tabs (`[` / `]`) + multi-select (`v`).

- `tgrs-egui` & `tgrs-egui-ui`: a graphical client on egui, with everything the other GUIs do.
- `tgrs-rune` & `tgrs-rune-ui`: a graphical client on [Rune](https://github.com/anomalyco/rune), with everything the other GUIs do.
- `gui.fonts_fallback`: the fonts for what `gui.font_family` lacks, by default the system's `sans-serif`, `monospace` and `emoji`. Only these are loaded, instead of every font of the system; a character none of them has is an empty box. `tgrs-gpui` tries them first, but still looks through the others.
- `tgrs-ratatui --demo`: sample chats without Telegram or a network, as the GUIs have.
- `tgrs-ratatui`: search across every chat (leader `g`), the next unread mention (leader `@`), Saved Messages (leader `0`), inline bots (`@gif cats`), emoji and GIFs in the sticker picker, shared media in profiles, and a caption that can still be edited when sending files.
- `tgrs-gpui`: widgets of `gpui-component` in the app's colors: a message box that grows and has undo, menus that work with the keyboard, scrollbars, and a password field that hides what is typed. `gui.show_avatars` and `gui.compact_mode` work.
- `tgrs-xilem`: the keyboard shortcuts `tgrs-gpui` has, including `↑` to edit the last message, `Ctrl+B` and the other formatting keys (for the whole message) and `Ctrl+V` for pictures and files; text boxes that get the focus when they open, `Shift+Enter` for a new line, and topics that look like chats.
- `tgrs-xilem`: messages with bold, italic, code, links and hidden spoilers, link previews, and the mouse as in `tgrs-gpui`: select part of a text to copy or quote it, right-click for the menu, double-click to reply, `Ctrl`+click or drag to select messages.
- GUIs: more chats load as the chat list is scrolled; a search says when it is running and when it found nothing.

### Fixed

- `tgrs-gpui`: shortcuts work before anything is clicked, and after a side panel closes.
- A message or draft of several lines takes one line in chat lists and quotes.
- `tgrs-gpui`: the picker button closes the picker instead of opening it again.
- `tgrs-gpui`: bold and italic text, code and spoilers are drawn as such with the default font, and the `↓` button is only there when there is something below.
- `tgrs-xilem`: all text has the configured font.
- GUIs: a group's header says `3 members`, not `3`.
- `tgrs-xilem`: forwarded messages said "Forwarded from" twice.
- GUIs: "Edit" is offered only for your own messages and a channel's posts; a private chat's info no longer lists "members"; bubbles wrap when the side panel narrows the chat.
- `tgrs-xilem`: tabs, emojis, stickers and shared pictures wrap in the side panel instead of running out of it.
- GUIs: "mark as read" and "mark as unread" did each other's job; leaving a group deleted it instead; pausing a download cancelled it; "copy message link" only showed the link; most errors were never shown; new messages in the open chat weren't marked read; a clicked notification didn't open its chat.
- GUIs: closing the window closes TDLib's database cleanly, and `logout` works on an encrypted database.
- `tgrs-gpui`: the timeline no longer jumps to its top when something changes while scrolled up, and the start of a chat is no longer loaded over and over.
- `--demo`: choosing a topic of a forum shows its messages instead of an empty chat.
- A reply or a silent message being prepared isn't lost when an earlier message is still being sent.

### Changed

- **Wayland only**: Hyprland, niri, KWin and other modern compositors; no X11, and no clipboard under GNOME. Copying and pasting no longer goes through `arboard`, `tgrs-egui` draws no title bar of its own, and `tgrs-rune` comes without support for screen readers. X11 is still compiled into `tgrs-xilem`, for Xilem asks for it.
- `tgrs-xilem` draws with Vello's GPU renderer (`imaging_vello_gpu`, on Xilem's main branch): a third less work for the GPU while scrolling.
- `tgrs-i18n` and `tgrs-assets`: the texts, and the icons, colors, sizes and fonts, are crates of their own.
- **`tgrs-ratatui` runs on the same session as the GUIs** (`tgrs_app::session`): its popups show the same things in the same order. Dropped or pasted files are asked about at once instead of being attached to the prompt; in that popup `alt+p` and `alt+f` replace `p`, `d` and `f`, which are now text of the caption. Actions that don't apply are left out of the menus instead of dimmed.
- **Texts in Fluent files** (`assets/locales/en/*.ftl`), shared by every frontend and built in; English is the only language so far.
- **Shared icons and design tokens in `assets/`**: every frontend takes its icons (`assets/icons/*.svg`, with a terminal glyph for each) and the GUIs their colours and sizes (`assets/tokens/telegram-night.json`) from there, built into the binaries. `gui.font_size` now sizes all text of both GUIs.
- **One shared session for every frontend**: `tgrs_app::session` holds what the GUIs used to keep each on their own (sign-in, chat list and folders, the timeline with jumps, reply-returns and selection, the composer with drafts, `@bot` inline queries and the sticker picker, every overlay and menu, media requests, status) as one state machine driven by actions, plus plain-data view models that already carry every string and flag a screen draws. `tgrs-gpui` and `tgrs-xilem` now only map input to actions and draw those view models. Both gained what only one had: a profile's phone, birthday and ID with its members, your own profile, every notification option per chat and per scope, cancelling a download.
- **One shared backend for every frontend**: signing in, the encrypted database's key and every request to Telegram run in `tgrs_app::bridge`; the TUI and the GUIs send it the same commands and show the same answers. In the GUIs, reporting now goes through Telegram's own steps, menus offer only what a chat allows, and deleting a chat, clearing a history or the cache and logging out a session ask for a second click. Sessions can be confirmed, finished downloads cleared, and newer messages load after a jump far back.
- Tags no longer publish to crates.io for now: a release is on GitHub only.
- **RAM optimizations across backend and GUIs**: reduced `tgrs-app` Tokio backend to 1 worker thread, evicted inactive `Store` `*_full_info` entries on chat switch, added bounded preview/minithumbnail/GIF caches with chat-switch eviction and narrower preload windows in `tgrs-gpui` and `tgrs-xilem`, and tightened GIF transcode bounds.

- **Renamed frontends and design systems by toolkit**: `tgrs` → `tgrs-ratatui`, `tgrs-tui-ui` → `tgrs-ratatui-ui`, `tgrs-gui` → `tgrs-xilem`, `tgrs-gui-ui` → `tgrs-xilem-ui`, alongside `tgrs-gpui` and `tgrs-gpui-ui`; compiled binary names match crate names (`tgrs-ratatui`, `tgrs-xilem`, `tgrs-gpui`).
- **Config migration (`[app]` → `[tui]`)**: `mouse_support`, `paste_support`, `show_status_bar`, `show_title_bar`, and `editor` now live under `[tui]` in `config.toml`, while shared keys (`use_emoji_icons`, `download_dir`, `file_chooser`) stay under `[app]`. Existing configs that still place those keys under `[app]` continue to work as fallbacks (`[tui]` takes precedence when both are set).
- Switched Secret Service keyring backend to `zbus-secret-service-keyring-store` 2 and migrated file/URL opening and the file chooser to `ashpd` (XDG Desktop Portal), removing `xdg-open` and `dbus` (`libdbus-sys`).
- Built for TDLib 1.8.72 (`tdlib-rs` updated): the system `tdjson` must be `>= 1.8.72`.

## [0.2.0] - 2026-12-08

### Added

- JPEG XL images can be sent as photos (`jxl` feature, on by default). Telegram takes none, so tgrs converts them to JPEG first, as Telegram Desktop does: the first frame, transparency over white, scaled to 2560 pixels on the long side, keeping the image's color profile. A file that can't be decoded is sent as a file, and the status bar says why. Sending as files keeps the `.jxl` as it is.
- Messages can be written and edited in your editor: `alt+e` in the prompt opens its text (a new message, a reply, an edit or a caption), `E` on one of your messages edits it there. The editor is `app.editor`, else `$EDITOR`, else `$VISUAL`, else `vi`.
- Files to send (`alt+u`) are picked in the desktop's own file dialog, through the XDG desktop portal, several at once (`file-chooser` feature, on by default). Without a portal the built-in explorer is shown, as it is with `app.file_chooser = "builtin"`.
- Sending images asks whether to send them as photos (compressed) or as files (original quality), in a popup with its own `[send_as]` keymap section. Other files are sent as files either way.
- libtgrs: `format_timestamp_on` and `format_short_timestamp_on`, which format a time as seen on a given day, are public.

### Changed

- Release binaries are stripped of debug symbols (smaller).
- Dependencies updated: ratatui-image 12; dependabot groups its updates into one weekly
  pull request.
- `alt+v` attaches files copied in a file manager, and images in the format they were copied in: PNG, JPEG, WebP, JPEG XL or GIF. It only read PNG images before, so an image copied as JPEG XL alone (or anything but PNG) gave "No image on the clipboard". On Wayland this no longer needs the `media-preview` feature.
- Dates and times are handled by jiff instead of chrono, which is no longer maintained (RUSTSEC-2026-0543). Timestamps look the same.
- Built for TDLib 1.8.70 (tdlib-rs updated): the system `tdjson` must be 1.8.70.

### Fixed

- The chat search's cursor stands after the text typed in Cyrillic, CJK or other non-ASCII
  scripts; it was placed by the text's length in bytes, past the end.
- A private chat's header says "Last seen within a week" (or a month), as the profile does;
  it showed "Last seen LastWeek", and "Empty" for an unknown status.
- A popup's title or hint that names one of several keys for an action (Privacy's "Enter
  changes") names the same key every run; it could show "Space" instead.
- Messages you sent could show twice in the chat: the copy shown while sending stayed next to the sent message once the history was loaded again.

## [0.1.0] - 2026-11-09

### Removed

- `app.frame_rate`: the screen is redrawn when something changes instead of at a fixed rate.
- In-app audio playback (`audio` and `voice-message` features, `rodio`, `ogg`, `audiopus`, ALSA and libopus): media is opened in external applications instead.
- Theme selector popup, theme switching and the remembered theme in `$XDG_STATE_HOME/tgrs/theme`: settings are only changed by editing `config.toml`.
- Palette themes (`themes/*.toml`, the bundled catppuccin, github, gruvbox, monokai, nord, onedark, tokyo and default themes), `--theme`, `app.theme` and `app.theme_enable`: tgrs follows the terminal's colors, and `theme.toml` overrides them.
- Photo viewer and the save-as file explorer: images are previewed in the chat, media is opened in external applications (`x`) and downloaded to `app.download_dir` (`s`).
- Commands `show_theme_selector`, `hide_theme_selector`, `switch_theme`, `view_photo_message`, `show_photo_viewer`, `hide_photo_viewer`, `photo_viewer_previous`, `photo_viewer_next`, `play_voice_message`, `start_file_download`, `hide_file_download_explorer`, `pinned_popup_view_photo` and `pinned_popup_play_voice`; keymap sections `[theme_selector]`, `[photo_viewer]` and `[file_download_explorer]`.
- Config keys `app.photo_max_dimension` and `app.photo_viewer_popup_size`: chat previews have a fixed size.

- Legacy config locations (`~/.tgrs`, `.tgrs-dev`, `.data`); only XDG directories are used.
- `app.toml`, `logger.toml` and `telegram.toml`, replaced by a single `config.toml`. `theme_filename`, `take_api_*_from_telegram_config` and the log file name options are gone.
- `--logout` flag, replaced by the `logout` subcommand.
- Commands that manage files: defaults apply when a config file is missing, and users copy, edit and remove the files themselves.
- Sending messages from the command line (`--send-message`): Telegram is only used through the TUI, so scripts and other programs can't act on the account.
- Writing to the user's config: keymaps are no longer upgraded in place and switching themes no longer rewrites `app.toml`.
- Dependencies `config`, `dirs`, `tracing-error` and the `env-filter` feature; `image` limited to GIF, JPEG, PNG and WebP decoding.
- CI workflows `ci-linux`, `cd` and `cleanup-caches`.

- Support for Windows, macOS and Android; `tgrs` now targets Linux only.
- Features that download, build or bundle native dependencies: `download-tdlib`, `local-tdlib`, `pkg-config`, `static`, `static-download`, `chafa-static` and `chafa-dyn`. TDLib (`tdjson`) and libdbus must be installed system-wide; TDLib is located via `pkg-config`.
- CI workflows for Windows, macOS and Android.
- Docker image (`Dockerfile`, Docker CI/publish workflows) and Nix flake.
- `build.rs`: release builds no longer copy default configs into the user's config directory; defaults are bundled in the binary and used when a file is missing.
- Rust examples (`examples/*.rs`).

### Changed

- Renamed the project from `tgt` to `tgrs`: the crates are `tgrs` and `libtgrs`, the binary is `tgrs`, the config, data and state directories are `$XDG_*_HOME/tgrs`.
- Telegram requests (sending, typing, read marks, drafts, history, pins, search) run in the background, so a slow network no longer freezes typing or drawing.
- Only the visible messages and chats are laid out on each frame.
- The prompt wraps long lines on screen and grows with them; its height follows the text.
- The chat and topic lists show the weekday for messages of the last week and the date for older ones, instead of the full date and time.
- The sessions popup tells the key that confirms a new sign-in when one is selected.

- Message keys follow concord's: `r` reacts (was reply, now `R`), `o` opens a URL (opening media moved to `x`). The actions menu starts with copy and uses the concord-style list (selection marker, key column, modal border).
- Edited messages and reaction changes are redrawn right away.
- The title bar is concord's one-line header (` tgrs - v1.0.0  Connected as Name `) and the status bar one line of key hints or the latest status message; the pressed key and terminal size are no longer shown.
- Function keys are shown as `F1` instead of `F(1)`.
- Chats in the chat list are separated by a blank line.
- A pane always has the focus: the chat list when `tgrs` starts (the chat while the chat list is hidden). `esc` closes a popup or leaves the prompt, but no longer leaves nothing focused.
- Muting or unmuting a chat elsewhere dims or undims it in the chat list right away.
- The chat list, the topic list and the archive are padded on top and on the right as much as on the left and the bottom; the chat is padded on top like under its newest message.
- Navigation like concord: `left`/`right` move focus between the chat list, chat and prompt (`right` in the chat list no longer opens the chat, `enter` does; `left` in the chat no longer unselects), `i` in the chat focuses the prompt and `esc` there returns to the chat. `alt+arrows` resize the focused pane instead of moving focus (`resize_pane_wider`, `resize_pane_narrower`, `resize_pane_taller`, `resize_pane_shorter`, `focus_next_pane`, `focus_previous_pane` commands); the chat list can be up to half the width.
- Leader menu like concord's: `space` lists the `[leader_menu]` keys and runs the pressed one; `space` `1` hides or shows the chat list (focus moves to the chat). `space` can be used in keymaps.
- The prompt and the message search no longer inherit plain-key bindings from `[core_window]` (like `q` and `space`), and typing in the chat search no longer triggers them.
- Enter sends the message, like concord; Alt+Enter, Ctrl+J and, in terminals with the kitty keyboard protocol (now requested at start), Shift+Enter and Ctrl+Enter insert a newline. Empty messages aren't sent.
- Split into a workspace: `libtgrs` (TDLib client, store and models, no UI) and the `tgrs` binary.
- Restructured `tgrs` into `cli`, `config`, `settings`, `logger`, `app`, `credentials`, `media`, `ui` and `utils` modules with a single settings resolver (`CLI > environment > config.toml > defaults`).
- Images, videos, GIFs and stickers are previewed under their messages in the chat with the new `media-preview` feature (on by default; build with `--no-default-features` to drop it), rendered by `ratatui-image` without chafa; `image` and `ratatui-image` are optional.
- CI, dependabot, `deny.toml` and `.typos.toml` follow the [rust-template](https://github.com/Gigas002/rust-template) setup; TDLib is built and cached by a composite action.

- Default config files moved from `config/` to `examples/`.
- Migrated to Rust edition 2024 and Cargo resolver v3.
- Replaced `lazy_static` with `std::sync::LazyLock`; trimmed unused dependency features (`config`, `tokio`, `futures`, `chrono`, `rodio`, `ratatui-image`, `arboard`).
- Switched to the [Gigas002/tdlib-rs](https://github.com/Gigas002/tdlib-rs) fork (TDLib 1.8.68, system `tdjson` via `pkg-config`).

### Added

- Logging in with a QR code: answer `qr` to the phone number prompt and scan the code shown in the terminal with a phone logged in to Telegram. `libtgrs`'s `Authenticator::phone_number` is replaced by `login`, which returns a `Login`.
- The mouse works in the message actions, reaction and link pickers and the leader menu: the wheel moves the highlight, a click highlights an entry, a second click runs it and a click outside closes the menu. The wheel also moves through pinned messages and the upload explorer, and a click outside closes them.
- The leader menu highlights an entry: `up`/`down` move it and `enter` runs it. Commands `leader_menu_previous`, `leader_menu_next` and `leader_menu_confirm`.
- `telegram.use_test_dc`: use Telegram's test servers, for development.
- `notifications` feature (default): desktop notifications for new messages through TDLib's notification API, so muted chats, mention-only settings and messages already read elsewhere stay silent; the open chat is never notified about. `[notifications] enabled` and `show_preview` in `config.toml`; the text is also hidden for chats that hide previews in Telegram.
- Clearing chat history: `X` in the chat list (or the chat actions) deletes every message of a chat for you, keeping the chat, and the chat actions also clear it for everyone where Telegram allows it (private chats, groups you run); both ask for a second press. Commands `clear_chat_history` and `clear_chat_history_for_everyone`.
- Silent messages: `alt+q` in the prompt sends the next message, file, album or sticker without sound for the recipients (the prompt's title says `🔕 without sound` until it's sent, and `alt+q` again turns it off). Command `prompt_toggle_silent`.
- Privacy settings: leader `P` shows who sees your last seen time, phone number, profile photo, bio, birthday and link in forwards, who can call you, invite you to groups or find you by number, and whether others see when you read their messages. `enter` moves a setting to its next audience (everybody, my contacts, nobody), keeping its exceptions, and `a`, `n` and `r` make the open private chat's person always, never or no longer an exception. Commands `show_privacy`, `hide_privacy`, `privacy_next`, `privacy_previous`, `privacy_cycle`, `privacy_always`, `privacy_never` and `privacy_follow`; keymap section `[privacy]`.
- Typing indicators: the open chat's title shows who is typing, recording, sending a file or choosing a sticker (`typing…` in private chats, `Ferris is typing…` in groups, only the open topic's in forums), and typing in the prompt tells the chat, every 4 seconds while it goes on (not for edits). `[privacy]` in `config.toml`: `send_typing`, and `appear_online` to stay offline (your last seen time shows) while tgrs runs.
- Notification settings: leader `N` shows Telegram's notification settings, which apply on every device: notifications, message previews, mentions and pinned messages for private chats, groups and channels, and the open chat's own ones, which cycle through `default`, on and off. Commands `show_notification_settings`, `hide_notification_settings`, `notification_settings_next`, `notification_settings_previous` and `notification_settings_toggle`; keymap section `[notification_settings]`. New `[notifications]` keys: `sound` (a freedesktop sound name, never played for silent messages), `quiet_hours` (e.g. `"23:00-07:00"`, may pass midnight), `open_on_click` (clicking a notification opens its chat, default on) and `unread_in_title` (the terminal's title counts unread messages in unmuted chats, e.g. `tgrs (3)`, and is restored on exit).
- Storage and auto-download settings: leader `S` shows the disk space used by downloaded files, the database and TDLib's log, with the 10 chats that have the most files; `C` deletes every cached file and `D` the highlighted chat's (each on a second press). `[media]` in `config.toml`: `auto_download_previews` and `max_preview_size_mb` decide which chat previews load without being asked (downloaded ones always show), and `cache_max_size_mb` / `cache_max_age_days` trim the cache at startup. Commands `show_storage`, `hide_storage`, `storage_next`, `storage_previous`, `storage_clear_all` and `storage_clear_chat`; keymap section `[storage]`.
- Downloads: leader `t` lists the files downloaded (`s`) or opened (`x`) from messages, latest first, with live progress from TDLib (downloaded and total size, percent, state). `p` pauses a download, keeping its data, or resumes it, which then saves or opens the file as first asked; `x` cancels and deletes the partial file, `enter` opens a finished one and `c` clears finished ones. A paused or cancelled download is no longer reported as failed. Commands `show_downloads`, `hide_downloads`, `downloads_next`, `downloads_previous`, `downloads_toggle_pause`, `downloads_cancel`, `downloads_open` and `downloads_clear_finished`; keymap section `[downloads]`.
- Albums: several files sent at once (dropped, pasted, or attached with `a` in the upload explorer, which stays open to pick more) go as albums of documents, at most 10 each and split evenly; the first file carries the caption and the first album the reply. The upload explorer's hint counts the attached files.
- Drop or paste files into the prompt: a paste that is only paths of existing files, as terminals paste dropped files (quoted, escaped or `file://` URIs), attaches them instead of typing them, and `alt+v` attaches the image on the clipboard as a PNG (with `media-preview`). The prompt's title lists the attachments; `enter` sends them, the first with the prompt's text as its caption and as the reply when replying, and `esc` turns them back into text. Command `prompt_paste_image`.
- Captions: a file picked in the upload explorer is sent with the prompt's text as its caption (none if the prompt is empty) and as a reply when replying, and the prompt and its draft are cleared; an edit in progress stays and isn't used. `e` on your own media message edits its caption, and sending it empty removes it; stickers and round videos have none, and the message actions say so. Failed uploads and edits are reported in the status bar instead of being dropped silently.
- Forward messages: `f` on the selected message (or "forward message" in the message actions) opens a popup to pick the destination among your chats and archived chats by typing part of its name, best match first; `enter` forwards, and `tab` toggles sending a copy without the original author. Forum chats get it in their General topic; protected messages can't be forwarded and the menu says so. Commands `forward_message`, `hide_forward`, `forward_next`, `forward_previous`, `forward_toggle_copy` and `forward_confirm`; keymap section `[forward]`.
- Active sessions: leader `d` lists the devices and apps logged in to your account (app, device, place, last active); `D` logs the highlighted one out and `T` every other one, each after a second press, and `c` confirms a new sign-in as yours. tgrs's own session is left to `tgrs logout`. A new, unconfirmed sign-in is announced in the status bar with its device and place. Commands `show_sessions`, `hide_sessions`, `sessions_next`, `sessions_previous`, `sessions_terminate`, `sessions_terminate_others` and `sessions_confirm`; keymap section `[sessions]`.
- Edit your profile: leader `e` (or `e` in your own profile) edits your first and last name, bio and username in a popup; `tab`/`shift+tab` move between fields, `enter` saves only what changed and `esc` closes. A first name is required and usernames are checked before saving; Telegram's refusals (a taken username, a bio that's too long) are shown in the popup at their field. Saving from your profile shows it again. Commands `show_edit_profile`, `hide_edit_profile`, `edit_profile_next_field`, `edit_profile_previous_field` and `edit_profile_confirm`; keymap section `[edit_profile]`.
- Drafts: what's written in the prompt and not sent is kept as the draft of its chat or forum topic and synced with Telegram, so it's saved when switching chats or leaving the prompt, comes back with the chat, and follows you to other devices; a draft changed elsewhere is loaded unless edited here. Chats and topics with a draft show `Draft:` and its text in the chat and topic lists. Editing a message leaves the draft alone, and cancelling a reply keeps the text instead of clearing it.
- Reorder pinned chats: `K`/`J` (or `shift+up`/`shift+down`) in the chat list and the archive move the selected pinned chat up or down among the pinned chats of its list, and the selection goes along. Commands `move_chat_up` and `move_chat_down`.
- Blocking and reporting: `B` in the chat list and the archive blocks or unblocks the person or bot of a private chat, and leader `b` lists everyone you've blocked to unblock them (`u` or `enter`). `!` reports the selected chat, or in the chat the selected message, step by step as Telegram asks: a reason, then maybe details. Both are also in the chat and message actions menus. Commands `toggle_chat_block`, `report_chat`, `report_message`, `show_blocked_list`, `hide_blocked_list`, `blocked_list_next`, `blocked_list_previous`, `blocked_list_unblock`, `hide_report`, `report_next`, `report_previous` and `report_confirm`; keymap sections `[report]` and `[blocked_list]`.
- Open a chat by username: `n` in the chat list and the archive (leader `n` elsewhere) asks for a public username (`@name`, `name` or a `t.me/name` link) and opens the person's, bot's, group's or channel's chat, even one not in the chat list; an unknown or invalid username is reported in the popup. Commands `show_find_chat`, `hide_find_chat` and `find_chat_confirm`; keymap section `[find_chat]`.
- Profiles: `i` in the chat list and the archive (or leader `i` for the open chat) shows a chat's profile, read only: a person's or bot's name, usernames, phone number, bio and birthday, last seen and ID, or a group's or channel's usernames, description and member count; leader `m` shows your own. The bio or description is loaded from Telegram when the profile opens. Commands `show_profile`, `show_my_profile`, `hide_profile`, `profile_scroll_up` and `profile_scroll_down`; keymap section `[profile]`.
- Chat actions: `a` in the chat list and the archive (or leader `c` for the open chat) lists what can be done with a chat, and each has its own key: mute/unmute (`m`), archive/unarchive (`A`), pin/unpin (`P`), mark as read/unread (`u`) and leave a group or channel or delete any other chat (`D`, confirmed by pressing it again). Chats marked as unread show an empty unread badge. Commands `show_chat_actions`, `hide_chat_actions`, `chat_actions_next`, `chat_actions_previous`, `chat_actions_confirm`, `toggle_chat_mute`, `toggle_chat_archive`, `toggle_chat_pin`, `toggle_chat_read` and `leave_chat`; keymap section `[chat_actions]`.
- Sticker picker (`alt+s`, leader `s`): the recent stickers and the installed sets as tabs over a grid of stickers, previewed as images with `media-preview` (animated ones by their thumbnail) or as their emoji; `enter` sends the selected sticker to the open chat or topic, as a reply when replying. Commands `show_sticker_picker`, `hide_sticker_picker`, `sticker_picker_left`, `sticker_picker_right`, `sticker_picker_up`, `sticker_picker_down`, `sticker_picker_next_set`, `sticker_picker_previous_set` and `sticker_picker_send`; keymap section `[sticker_picker]`.
- Archived chats: a `📦 Archived chats` row at the top of the chat list names them and counts the unread ones; opening it shows them in a resizable pane right of the chat list, like a forum's topics, and opening a chat from the chat list closes it. Commands `focus_archive_list` (`alt+a`), `toggle_archive_list` (`alt+b`, leader `3`), `archive_list_next`, `archive_list_previous` and `archive_list_open`; keymap section `[archive_list]`.
- Groups with topics (forums): opening one shows its topics in a resizable pane right of the chat list; the chat shows the open topic's messages, and sending, uploads, search and pinned messages stay in that topic. Commands `focus_topic_list` (`alt+t`), `toggle_topic_list` (`alt+m`, leader `2`), `topic_list_next`, `topic_list_previous` and `topic_list_open`; keymap section `[topic_list]`.
- The two-step verification password is masked with `*` when logging in on the terminal (Backspace and Ctrl+U edit it, Ctrl+C quits).
- Concord-like media handling: `x` opens the media of the selected message (photo, video, GIF, audio, voice/video message, sticker or file) in the default application via `xdg-open`, `s` downloads to `app.download_dir` (default `$XDG_DOWNLOAD_DIR` or `~/Downloads`) without overwriting files. Programs and scripts are refused by `x` and can only be downloaded.
- Message actions menu (`Enter` in the chat) listing every message action with its key; unavailable actions are dimmed.
- `keychain` feature (default): the TDLib database is encrypted with a key kept in the system keychain (Secret Service); `[credentials] store = "auto" | "keychain" | "plain"`. Existing databases are encrypted on the next start; `tgrs logout` removes the key.
- Captions, videos, GIFs, video messages and stickers are shown in the chat with their duration or size.
- Subcommand `logout`; options `--config`, `--keymap`, `--theme` (paths to `config.toml`, `keymap.toml` and `theme.toml`), `--log-dir`, `--log-level` and `-v`/`-q`.
- Concord-style theme: the UI follows the terminal's colors (default foreground/background and ANSI palette, dim for secondary text). `theme.toml` overrides named Highlight Groups that inherit from each other, border shapes per surface (`[ui.border]`) and the selection marker (`[ui.indicator]`); invalid entries are skipped with a warning.
- Concord-style message layout: consecutive messages from one sender within 7 minutes share a header (name, time, `(edited)`, ✓/✓✓ for sent/read), day separators, a ` New ` divider before the first unread message, replies as a muted `↪ Name preview` line, attachments as `[photo] 1.2 MiB` labels, and the selected message framed by a rounded card instead of a highlighted background. Links, mentions and code are drawn with the `MessageLink`, `MentionOther` and `InlineCode` groups.
- Reactions: shown under their messages (yours highlighted, custom emoji as `✦`), and `r` opens a picker of the emoji the chat allows; picking one of yours removes it, `1`-`9` and `0` pick directly.
- Message actions like concord's: open URL (`o`, picked from a list when there are several), go to the replied message (`g`), pin/unpin (`P`), copy the message link (`L`). Pinned messages show 📌. Only web, e-mail, phone and `tg:` links are opened.
- `[picker]` keymap section for the reaction and URL picker.
- Concord-style panes: every pane is fully bordered with its title in the border (`Chats`, the chat's icon, name and status, `Message <chat>`), the focused one highlighted, and a hint while no chat is open. The composer shows a ` n / 4096 ` character count while typing.
- Chat list rows like concord's channel list: the `▸` selection marker, an icon per chat type (👤 person, 🤖 bot, 🔖 saved messages, 🔒 secret chat, 👥 group, 📢 channel), a green dot for online contacts, the time of the last message on the right, and under the name a `You:`/`Name:` preview with badges for pinned chats (📌), unread mentions (`@`) and the unread count; muted chats are dimmed.
- `docs/ARCHITECTURE.md`.

- `static` feature to statically link `tdjson` (use with `download-tdlib` or `local-tdlib`); no runtime `tdjson` dependency needed. Powered by **tdlib-rs v1.4.0**.
- CI: `static` feature combinations (`local-tdlib,static`, `download-tdlib,static`) in Linux, macOS, and Windows workflows.
- CI: Android cross-compilation workflow (`aarch64-linux-android`, `x86_64-linux-android`) with static linking.
- Command guide popup (`Alt+F1`) listing keybindings from `keymap.toml`.
- Theme switcher with dynamic theme discovery; theme choice can persist (see docs for release vs debug behaviour).
- Server-side chat message search (TDLib), search overlay, jump-to-message, and `Alt+C` to restore default message order; search errors surface in the status bar.
- Photo viewer for images with keyboard navigation, lazy-loaded history, layout improvements, and keybinding hints loaded from config.
- Mouse support: click-to-focus chat list, chat, and prompt; scroll in list and chat; click chat list items to open a chat (fixed row height for hit testing).
- Multi-line messages in the chat (send and display) and related editing fixes.
- Voice and audio message playback (optional build feature; see README).
- Voice/video call placeholders in the chat list so those chats do not show as empty.
- Pin indicator (📌) for pinned chats in the chat list.
- Pinned messages for the open chat: pinned strip with preview and shortcut hint, `Shift+Tab` / `BackTab` to open a pinned-messages popup (from chat or chat list), browse pins, jump to a pin with Enter, open photo/voice from the popup; `Alt+S` save-as flow for photos/documents with a Ratatui file explorer; `Alt+U` file upload explorer with Ratatui theming.
- Config and data paths aligned with XDG Base Directory (with migration/fixes for prior layout).
- GitHub Actions: Docker workflow; Windows ARM CI; TDLib **1.3.0** with updated **tdlib-rs**, Dockerfile and CI adjustments; Linux image/chafa-related workflow fixes.

### Changed

- Upgraded **tdlib-rs** to v1.4.0 (new `static` feature, `ureq` replaces `reqwest`, Android support, `#[link]` attribute removed from tdjson FFI).
- UI render-on-demand to reduce idle CPU while keeping Telegram-driven updates responsive.
- Focus tracking uses atomics instead of a mutex for lock-free reads/writes.
- Hardcoded keys moved into `keymap.toml`; keymaps merge defaults with user config and load dynamically (including photo viewer hints).
- Chat message list uses bottom-anchored layout to avoid large gaps; reply target highlighting; reply/edit rules (e.g. no editing others’ messages).
- Dependency and toolchain updates (e.g. `rodio` 0.22, `ratatui-image`, `toml`, `clap`, Docker actions, and other crates).

### Fixed

- Keys typed while the first image preview loaded could be lost, and image previews could fall back to blocks in terminals with graphics: the terminal is now asked how it draws images at start-up, before keys are read.
- Editing a message or restoring a draft put the cursor before the text instead of after it.
- Copying selected text in the prompt crashed when the clipboard refused it; copying a message now says why it failed.
- Loading older history kept asking TDLib when it returned no older messages.
- The status bar showed the chat's hints (Space menu, q quit, Enter message actions) everywhere, also in the prompt where those keys type or send; it now follows the focus, with the shortest key of each action.
- The first click in an unfocused pane only focused it: one click now opens the chat or acts on the item.
- Closing the command guide moved the focus to the chat list instead of back where it was opened.
- The leader menu lost its last entries in short terminals; it now uses two columns when it doesn't fit.
- Group chat previews read `Bob Samp…Hello` when the name was cut, and `…: He…` in a narrow list; the name now keeps its `: `, or is left out when there's no room.
- Search results ran a caption into its media label (`📷 PhotoA caption`).
- Editing, deleting or copying a message said nothing when it couldn't be done.
- The command guide's first section was called `None state (global)`, and pane toggles described themselves as `chat_list`, `archive_list` and `topic_list`.
- Online users' profiles read `Last seen  online`.
- Menus showed `Ctrl+c copy message` instead of the shorter `y`.
- Long messages were sent with line breaks where the prompt wrapped them.
- Esc didn't leave the chat search, so `q` and other keys were typed into it.
- An unfocused prompt with a multi-line draft asked for a smaller size on every frame.
- TDLib's start-up log no longer floods the terminal before login: its verbosity and log file are set before the first client is created.
- Closing the input (Ctrl+D) at a login prompt quits instead of asking again forever.
- Keys bound to capital letters (`D`, `R`, `P`, `L`, or `shift+x`) never matched: terminals report them with Shift, which is now dropped for letters.
- Text links show their text instead of the URL, and mentions of users without a username show the name instead of a user id.
- Formatting after emoji landing on the wrong characters: TDLib's UTF-16 entity offsets are converted to characters.
- Senders whose name isn't known yet are shown as `Unknown` instead of an empty header.
- Stack overflow in the prompt when wrapping at the window edge (`insert_newline` no longer recurses through `insert('\n')`).
- Occasional startup hangs and chat list refresh hangs.
- Chat search reliability and clearer failure feedback via the status bar.
- `q` incorrectly triggering quit while typing in the prompt (context-aware key handling).
- The prompt send shortcut is configurable as `prompt_send_message`, allowing terminals that reserve `Alt+Enter` to use another key.
- Chat list: scrolling, unread badge refresh when opening chats, refresh on launch, wrong unread count when a message arrives in the open chat, updates after server-side deletes, and `DeleteMessages` from cache vs real deletes.
- Duplicate last message when scrolling; chat history performance regressions; config creation/loading issues; popup and list quirks.
- Reply flow, reply styling, and copying messages with history restore.
- Photo viewer: focus return to chat on close; dynamic keymap text in the viewer.
- Docker build with newer `rodio` API; path/config bugs on the XDG rework; theme readability (`item_message_content` and post-processing).
- Tests and CI (incl. Windows `ratatui-image` picker, timeouts, `Alt+C` test on Windows).

## [1.0.0] - 2024-08-09

### Added

#### Telegram API
- project configuration for APIs
- Authentication
- Receive messages
- Send messages
- Handle updates from server
- Handle login
- Handle logout
- Handle view message
- Change user status to online and offline
- Display messages with time of arrival
- Display if messages have been read
- Edit message
- Delete message
- Copy message
- Reply message
- Handle message edited

#### Config
- Logger config
- Keybindings config
- App config
- Theme config
- Telegram config

#### CI/CD
- CI for Linux
- CI for MacOS Intel
- CI for MacOS arm64
- CI for Windows
- CD for release

### Changed

### Fixed
