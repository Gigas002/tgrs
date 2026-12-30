# Telegram Desktop (`tdesktop`) vs. `tgrs` Feature Parity Matrix & Backend Comparison

Single source of truth for feature parity between official **Telegram Desktop (`tdesktop`)** and **`tgrs`**, plus a protocol and engine comparison between **`grammers`** (`tgrs-engine`) and **`td` / TDLib** (`tgrs-tdlib`).

For visual layout geometry, W3C design tokens, and Penpot design-system sync, see [`docs/TDESKTOP_UI_SPEC.md`](TDESKTOP_UI_SPEC.md). For Telegram API Terms of Service and MTProto security requirements, see [`docs/COMPLIANCE.md`](COMPLIANCE.md). For architectural decisions and current policy boundaries, see [`docs/DECISIONS.md`](DECISIONS.md).

## Reference Snapshots

| Reference | Version / Commit | Protocol / API Surface |
| --- | --- | --- |
| **`tdesktop`** (`../tdesktop`) | `v7.5.4+` (`ee5819bf39`, `dev`) | MTProto **Layer 237** (`Telegram/SourceFiles/mtproto/scheme/api.tl`) |
| **`grammers`** (`../grammers`) | `Gigas002/grammers` `v0.13.0` (`d5a6a30`) | MTProto **Layer 238** (`grammers-tl-types` + opt-in feature-gated `grammers-client` wrappers, `16` desktop update families) |
| **`td` (TDLib)** (`../td`) | `1.8.73` (`61f2c63ee`); bound via `Gigas002/tdlib-rs` `1.8.73` (`ad6bf35`) | MTProto **Layer 238** (`1,147` `td_api` functions, `2,402` types/updates, `87` domain managers) |
| **`tgrs`** (this repo) | `0.4.0` (`master` / `chore/pin-grammers-d5a6a30`) | 17 workspace crates: `tgrs-core`, `tgrs-engine` (default), `tgrs-tdlib` (optional), `tgrs-client`, `tgrs-app`, 4 design systems, 4 frontends (`tgrs-rune`, `tgrs-gpui`, `tgrs-xilem`, `tgrs-ratatui`) |

## Status Key

- `[x]` — Implemented and wired in this layer.
- `[~]` — Partially implemented, limited, or has concrete gaps/stubs (details in **Gaps & Notes**).
- `[ ]` — Not implemented.
- `—` — Not applicable to this layer (e.g., pure-UI feature in a backend column, or GUI-only layout in TUI).
- Policy tags are noted inline next to `[ ]` / `[~]` (never hiding unimplemented status):
  - **`Policy: DECISIONS.md`** — Currently omitted by an explicit architectural decision in [`DECISIONS.md`](DECISIONS.md) (revisit if 1:1 parity requires it).
  - **`Terms: COMPLIANCE.md`** — Governed by Telegram API Terms of Service or MTProto security rules in [`COMPLIANCE.md`](COMPLIANCE.md).

Column shorthand in Part II:
- **`Engine`**: `tgrs-engine` (`grammers` backend, default)
- **`TDLib`**: `tgrs-tdlib` (`tdlib-rs` / `td` backend, optional feature `tdlib`)
- **`App`**: `tgrs-core` + `tgrs-app` (`session`, `bridge`, `theme`, platform services)
- **`3 GUIs`**: `tgrs-rune`, `tgrs-gpui`, `tgrs-xilem` (per-GUI differences noted inline and summarized in Part III; `tgrs-egui` was purged in M2 `#33`)
- **`TUI`**: `tgrs-ratatui`

---

## Executive Summary

`tgrs` implements the core desktop cloud-messenger workflow across four frontends sharing one headless `tgrs-app::session` state machine: multi-step sign-in (phone + country picker, QR, code + SMS resend, 2FA, registration), chat list with 6 built-in folder filters, fuzzy search, pinned/muted/archived chats, forum topic viewing, bottom-anchored message timeline with grouping/tails/date & unread dividers, inline text selection and multi-select, reply/quote-reply/reply-return, forward with "hide sender", edit/delete/pin, reactions, in-chat and cross-chat global search, shared media browser (7 tabs), basic profile view/edit, inline `@bot` queries, downloads manager, local storage cleanup, active sessions, privacy/notification settings, blocking/reporting, sponsored messages, and a unified hot-reloading `theme.toml` system.

**Three key findings for 1:1 parity planning:**

1. **`tgrs-engine` (`grammers`) now matches `tgrs-tdlib` across all already-exposed `tgrs-app` workflows (M1 + M3 complete, on `grammers v0.13.0` Layer 238)**: encrypted `engine.db` (ChaCha20-Poly1305 AEAD), real privacy/reporting/email/mentions, Layer 238 entity decode & Telegram Markdown send/edit/caption, multi-file `sendMultiMedia` albums with filenames/MIME & `silent`, >100 dialog pagination & upfront `is_forum`/group/profile metadata + paginated forum topics, real stickers & chat-allowed/custom/paid reactions with single-emoji unreact, all 12 inline bot result kinds, per-chat notification overrides, full `DesktopUpdate` live sync, paginated pinned/blocked lists, active session metadata, dedicated download/upload file connections, and opt-in CDN RSA-key + SHA-256 verified CDN downloads (`--features cdn`).
2. **Large `tdesktop` v7.5.4 subsystems are completely absent from `tgrs-core`/`tgrs-app`**: server-synced custom Chat Folders CRUD, full Group/Channel/Forum administration (create, edit, permissions, invite links, join requests, admin log, stats, comments), Polls/Quizzes/Checklists, Scheduled messages & Message Stash, Contacts management, Multi-account, Local Passcode & 2FA Cloud Password management, Voice/Video message recording & transcription, Translation, In-app Media Lightbox / Streaming Audio & Video Player / Photo & Video Editor *(currently `Policy: DECISIONS.md`)*, 1:1 & Group Calls / Live Streams, Stories, Bot Keyboards & Mini Apps / WebView, Payments / Stars / Gifts / TON Wallet / Passport / Premium / Business, Data Export, Interactive Proxy / Language / Theme / Shortcuts UI, and System Tray / Multi-window.
3. **Per-frontend deltas remain inside `tgrs-xilem` (3rd-class)** (unmasked 2FA password, no popovers—menus & picker reuse `Panel::Info`, initials-only avatars, whole-message formatting instead of selection, list-only inline bot panel, non-clickable photo previews, X11-only drag-and-drop). *(M2 closed the `tgrs-gpui` and `tgrs-ratatui` deltas: GPUI window-wide drop & inline code font size; Ratatui hidden/toggleable spoilers, forward headers, link previews, `group_window_secs`, interactive sponsored card, and `Up`-to-edit.)*

---

## Part I — `grammers` vs. `td` (`tdlib`) Matrix

### A. Upstream Library & Engine Architecture (`../grammers` vs. `../td`)

| Dimension | `grammers` (`Gigas002/grammers` `v0.13.0`, `d5a6a30`) | `td` / TDLib (`1.8.73`, `61f2c63ee` + `tdlib-rs` `1.8.73`) | Impact on `tgrs` Parity Planning |
| --- | --- | --- | --- |
| **MTProto Layer & Schema** | **Layer 238** (`grammers-tl-types/tl/api.tl`) — matches TDLib `1.8.73` (`Layer 238`). | **Layer 238** (`1,147` high-level `td_api` functions, `2,402` types/updates, `87` domain managers; `telegram_api.tl` Layer 238). | Both speak MTProto Layer 238; `grammers` keeps optional domains feature-gated while `td` bundles stateful C++ managers. |
| **Language, Safety & Build** | Pure Rust workspace (`8` crates), `#![forbid(unsafe_code)]`, Cargo-only build (Linux + Windows), zero C++ toolchain needed. | C++17 library (`CMake`, `OpenSSL`, `zlib`, `SQLite`), linked via FFI (`tdlib-rs` fork currently Linux-only in `tgrs`). | `grammers` enables frictionless Windows/Linux builds and default releases without shipping `libtdjson`. |
| **Cryptography** | Pure Rust (`crypto-bigint`, `crypto-primes`, `aes`, `sha2`, `zeroize`) — DH, RSA, AES-IGE, obfuscated CTR, 2FA SRP. Solo-reviewed (`COMPLIANCE.md`). | OpenSSL + battle-tested upstream Telegram C++ MTProto & `tde2e` implementation. | Both cover MTProto 2.0 & SRP; `grammers` lacks `tde2e` (group call E2EE) and Secret Chat DH/rekeying. |
| **High-Level API Coverage** | `grammers-client` wraps core methods plus opt-in M2–M4 & polish feature-gated modules (`scheduler`, `cdn`, `transfers`, `desktop-updates`, `entities`, `auth-extended`, `reactions`, `stickers`, `inline-bots`, `account-settings`, `folders`, `topics`, `drafts`, `message-links`, `contacts`, `scheduling`, `polls`, `bots-extended`, `peer-admin`, `profile`, `translate`, `transcribe`, `passkeys`, `calls`, `stories`, `sponsored`, `file-cache`). Everything else uses raw `client.invoke(tl::functions::...)`. | Complete stateful domain API covering almost all Telegram features (`AccountManager`, `AuthManager`, `ChatManager`, `MessagesManager`, `DialogFilterManager`, `ForumTopicManager`, `PollManager`, `StoryManager`, `CallManager`, `GroupCallManager`, `SecretChatsManager`, `BusinessManager`, `StarManager`, `StarGiftManager`, `TonWalletManager`, `WebAppManager`, etc.). | Opt-in `grammers` wrappers give typed Rust ergonomics without TDLib's monolithic coupling while keeping default builds minimal. |
| **Local Storage & DB Encryption** | `grammers-session` stores DC options, auth keys, `pts`/`qts`/`seq` update state, and peer `access_hash`es (`MemorySession`, `SqliteSession`, `TursoSession` + opt-in `encrypted-storage` AEAD). `tgrs-engine` adds `engine.db` (`rusqlite`/optional `turso`) sealing `auth_keys` AND all cached tables (`chats`, `users`, `topics`, `messages`, `send_queue`) with per-row AAD `ChaCha20-Poly1305` (`Zeroizing` keychain key, in-memory decrypted search, key rotation + vacuum). | Built-in **SQLCipher** full-database encryption for chats, users, messages, full-text search index, files metadata, drafts, stories, notifications, and settings. | Both backends encrypt cached messages/chats at rest; `tgrs-engine` avoids C SQLCipher deps and keeps `#![forbid(unsafe_code)]`, while offline search runs by decrypting cached rows in memory. |
| **Update Stream & Gap Recovery** | `grammers-session::MessageBox` + `UpdatesReceiver` tracks `pts`/`qts`/`seq`/channel `pts` and fetches diffs; `grammers-client` (`desktop-updates`) decodes 16 desktop state-sync update families wired into `tgrs-engine`'s `UpdateApplier` + `engine.db`. | Automatic multi-DC `UpdatesManager` + `PtsManager` + `StateManager` reconciling chats, topics, positions, unread/mention counts, drafts, full info, and deletions transparently. | Both backends reconcile live messages, drafts, pins, folders, topics, titles, blocks, reactions, read state, typing, and deletions. |
| **Rate Limits & Flood Waits** | `grammers-mtsender` / `grammers-client` (`scheduler` feature) provides a 3-lane priority `RequestScheduler` (`Interactive` > `Media` > `Background`), per-method/global cooldowns, and structured `RpcFailureKind` classification, adopted directly by `tgrs-engine`. | Built-in automatic per-method rate limiting, flood-wait scheduling, retry backoff, and request coalescing inside TDLib. | Both compliant with API Terms §1.3; `tgrs-engine` scheduler is explicitly testable via `FakeTransport` and clock injection. |
| **File Downloads, Uploads & CDN** | `grammers-client` provides dedicated file connections (2 download, 4 upload via `invoke_for_files`), chunked transfer (`512 KiB`, DC 303 migrate), opt-in `transfers` & `file-cache`, and opt-in `cdn` (CDN PEM RSA keys via `help.getCdnConfig` + `invoke_in_cdn`, AES-256-CTR + SHA-256 verification, and main-DC fallback). `tgrs-engine` uses `invoke_for_files` for downloads and wires `cdn` behind an off-by-default Cargo feature. | `DownloadManager` + `FileReferenceManager` + `StorageManager`: priority queues, parallel multi-connection chunks, streaming offsets, persistent pause/resume, automatic `FILE_REFERENCE_EXPIRED` refresh across all object types, and **SHA-256 verified CDN downloads**. | Both backends support dedicated file connections, resumable downloads, file-reference refresh, and SHA-256 verified CDN downloads (`--features cdn` in `tgrs-engine`). |
| **Proxies & Transports** | `grammers-mtsender`: TCP (`Abridged`, `Intermediate`, `PaddedIntermediate`, `Full`, `Obfuscated`), SOCKS5, HTTP `CONNECT` (Basic auth, `http_only`), MTProto proxy (standard, `dd` padded, and `ee` FakeTLS secrets via `mtproto://`, `mtproxy://`, `tg://proxy`), `ping_proxy`, `ProxyPool` live replacement & failover, and `ipv6_fallback`. | TCP/HTTP/IPv6/WebSocket fallback, SOCKS5, HTTP, MTProto proxy, built-in `pingProxy`, `testProxy`, proxy list CRUD, and `getProxyLink`. | Both support multi-proxy failover, FakeTLS `ee` MTProto proxies, and latency probing (interactive proxy UI planned in M5). |
| **Secret Chats (E2EE)** | Not supported in `grammers` (nor in `tdesktop`). | Full `SecretChatsManager` in `td` (currently disabled via `use_secret_chats = false` in `tgrs-tdlib`). | Not required for `tdesktop` 1:1 parity (`tdesktop` itself does not support Secret Chats). |
| **Calls & Group Calls** | Opt-in `calls` feature wraps 1:1 VoIP & group/conference call signaling (`phone.*`, including `tde2e` join & chain-block hooks); no `tde2e` state machine or WebRTC/`tgcalls` media engine yet. | `CallManager` + `GroupCallManager` signaling + `tde2e` library in `td` (WebRTC/`tgcalls` audio/video engine still external). | Both backends require an external WebRTC/tgcalls media stack to implement calls. |
| **Markdown / HTML Parsing** | Opt-in `entities`, `markdown`, and `html` features in `grammers-client` covering all 26 Layer 238 `MessageEntity` variants, safe UTF-16/UTF-8 conversion, and zero-dependency `parse_telegram_markdown` (wired into `tgrs-engine`). | Built-in `parseTextEntities` / `parseMarkdown` / `getMarkdownText` in `td`. | Both backends decode incoming entities and parse outgoing Markdown for sends, edits, and captions. |
| **Offline Demo & Replay Testing** | `tgrs-engine` has `MtprotoTransport` trait + `FakeTransport` + sanitized JSONL `replay` harness verifying state against TDLib semantics without live network. | Requires real TDLib binary (live or test DC); `tgrs-app` uses a separate in-memory `demo` backend. | `tgrs-engine`'s transport abstraction makes deterministic regression testing much stronger. |

### B. Protocol & Engine Capability Matrix: `grammers` vs. `td` vs. `tgrs-engine` vs. `tgrs-tdlib`

Legend for upstream columns: **HL** = High-level wrapper/manager built in; **TL** = Raw `tl::functions` / `tl::types` available (caller builds state/logic); **No** = Not supported by library.

| Protocol Domain | Upstream `grammers` (`d5a6a30`) | Upstream `td` (`1.8.73`) | `tgrs-engine` (wired) | `tgrs-tdlib` (wired) | Key Implementation Delta in `tgrs` |
| --- | --- | --- | --- | --- | --- |
| **Phone / Code / 2FA / Sign-up / Resend** | HL + TL | HL (`AuthManager`) | `[x]` | `[x]` | `tgrs-engine` also fetches nearest-DC country & supports `leaves_qr = true`. |
| **QR Login** | HL (`auth-extended`) + TL | HL (`requestQrCodeAuthentication`) | `[x]` | `[x]` | `tgrs-tdlib` sets `leaves_qr = false` (cannot return to phone while QR active). |
| **Email Login / Verification** | HL (`auth-extended`) + TL | HL (`AuthManager`) | `[x]` | `[x]` | Wired in both backends (Layer 238 `SetUpEmailRequired` & `EmailCode` handled in `tgrs-engine`). |
| **Passkeys (WebAuthn)** | HL (`passkeys`) + TL (Layer 238) | HL (`AuthManager`) | `[ ]` | `[ ]` | Opt-in wrapper in `grammers-client`; not wired in either `tgrs` adapter yet. |
| **Cloud 2FA Password CRUD** | HL (`account-settings`) + TL | HL (`PasswordManager`) | `[ ]` | `[ ]` | Opt-in wrapper in `grammers-client`; not wired in either `tgrs` adapter yet. |
| **Active Sessions & Unconfirmed Alerts** | HL (`account-settings`) + TL | HL (`AccountManager`) | `[x]` | `[x]` | Both map `device_kind` (`Phone`/`Browser`/`Computer`), `is_password_pending`, `location`, and `online` status. |
| **Connected Websites** | HL (`account-settings`) + TL | HL (`AccountManager`) | `[ ]` | `[ ]` | Opt-in wrapper in `grammers-client`; not wired in `tgrs-app` UI yet. |
| **Dialogs / Chat List & Pagination** | HL (`iter_dialogs`) + TL | HL (`DialogManager`) | `[x]` | `[x]` | Both paginate beyond 100 dialogs and populate `BasicGroupRecord` / `SupergroupRecord` (`is_forum`, member count, usernames) upfront. |
| **Custom Chat Folders (Filters)** | HL (`folders`) + TL | HL (`DialogFilterManager`) | `[ ]` | `[ ]` | Opt-in wrapper in `grammers-client`; `tgrs-app` UI planned in M5. |
| **History, Replies & Pinned Messages** | HL + TL | HL (`MessagesManager`) | `[x]` | `[x]` | Both paginate pinned messages beyond 50. |
| **Text Entities & Markdown Send/Receive** | HL (`entities`, `markdown`, `html`) + TL | HL (`parseMarkdown` / `FormattedText`) | `[x]` | `[x]` | Both decode all styled Layer 238 entities (UTF-16 emoji-safe) and parse outgoing Markdown on send/edit/caption. |
| **Send Text / Silent / Albums / Filenames** | HL (`send_message`, `send_album`) + TL | HL (`MessagesManager`) | `[x]` | `[x]` | Both honor `to.silent`, send up to 10-item albums (`sendMultiMedia`), partition `SendAs::Photos`, and include filenames & real MIME types. |
| **Edit Text & Media Captions** | HL (`edit_message`) + TL | HL (`MessagesManager`) | `[x]` | `[x]` | Both parse Markdown on edits and preserve `MessageContentType::Media` attachments during caption edits. |
| **Delete & Forward Messages** | HL + TL | HL (`MessagesManager`) | `[x]` | `[x]` | Both return failed-forward count (`0` on full success) and enforce `can_be_forwarded`. |
| **Auto-Delete Timers & Self-Destruct Media** | TL (`ttl_period`, `ttl_seconds`) | HL (`MessagesManager`) | `[x]` | `[x]` | `tgrs-engine` strips self-destructing media (never downloads) and runs 30s expiry reaper + history reconciliation (`COMPLIANCE.md`). |
| **Scheduled Messages** | HL (`scheduling`) + TL | HL (`MessagesManager`) | `[x]` | `[x]` | Opt-in behind `--features scheduled-messages` (`#51`): schedule at time / send-when-online, list/send-now/delete queue, plus local Message Stash (`Ctrl+S`). |
| **Cloud Drafts (Write + Live Sync)** | HL (`desktop-updates`) + TL | HL (`DraftMessageManager`) | `[x]` | `[x]` | Both write cloud drafts and reconcile live `UpdateDraftMessage` across chats and forum topics. |
| **Search (Chat, Global, Shared Media, Mentions)** | HL + TL | HL (`MessageQueryManager`) | `[x]` | `[x]` | `tgrs-engine` queries `messages.getUnreadMentions`, clears them via `messages.readMentions` on mark-read, and falls back to decrypted in-memory search offline. |
| **Reactions (Available, Toggle, Custom, Paid)** | HL (`reactions`) + TL | HL (`ReactionManager`) | `[x]` | `[x]` | Both query chat-allowed reactions, render custom (`✨`) and paid (`⭐`) reactions, and preserve other own reactions on single-emoji unreact. |
| **Polls, Quizzes & Checklists** | HL (`polls`) + TL | HL (`PollManager`, `MessagesManager`) | `[ ]` | `[ ]` | Opt-in wrapper in `grammers-client`; `tgrs-app` UI planned in M6. |
| **Stickers, Custom Emoji & GIFs** | HL (`stickers`) + TL | HL (`StickersManager`, `AnimationsManager`) | `[x]` | `[x]` | Both load recent + installed sticker sets, register previews, and send real `InputMediaDocument` stickers. |
| **Inline Bots & Bot Keyboards / WebApps** | HL (`inline-bots`, `bots-extended`) + TL | HL (`InlineQueriesManager`, `CallbackQueriesManager`, `WebAppManager`) | `[~]` | `[~]` | Both support `@bot query` across all 12 `InlineResultKind`s with previews/GIFs & `silent` (bot keyboards/WebApps planned in M6/M8). |
| **Forum Topics (Read & Manage)** | HL (`topics`) + TL | HL (`ForumTopicManager`) | `[~]` | `[~]` | Both detect forums upfront (`is_forum`), paginate all topics, populate `last_message` & `draft`, and sync live topic pin/read/mute updates (create/edit UI planned in M5). |
| **Profile Load & Edit** | HL + TL | HL (`UserManager`, `ChatManager`) | `[x]` | `[x]` | Both populate `bot_description`, `birthdate`, basic-group `members`, `is_forum`, and active usernames. |
| **Contacts CRUD** | HL (`contacts`) + TL | HL (`UserManager`) | `[x]` | `[x]` | Opt-in behind `--features contacts` (`#50`): searchable Contacts book (`Ctrl+J`), add/import/delete/share contacts, and contact card messages. |
| **Privacy Rules & Read Date** | HL (`account-settings`) + TL | HL (`PrivacyManager`) | `[x]` | `[x]` | Both backends fetch and persist all 9 `PrivacySetting`s (audience + user/chat exceptions) and `show_read_date`. |
| **Notification Settings (Scopes & Per-Chat)** | HL (`account-settings`) + TL | HL (`NotificationSettingsManager`) | `[x]` | `[x]` | Both support scope defaults, per-chat `InputNotifyPeer` overrides, `None` reset, and `Mentions`/`PinnedMessages` toggles. |
| **Blocking & Reporting** | HL (`account-settings`) + TL | HL (`DialogManager`, `MessagesManager`) | `[x]` | `[x]` | Both backends paginate blocked peers (>100 with chat/channel titles) and wire multi-step `messages.report`. |
| **Groups/Channels Admin, Invite Links, Stats** | HL (`peer-admin`) + TL | HL (`ChatManager`, `DialogParticipantManager`, `DialogInviteLinkManager`, `StatisticsManager`) | `[ ]` | `[ ]` | Basic-group leave (`leave_chat`) works; opt-in `peer-admin` wrapper ready in `grammers-client`; UI planned in M6. |
| **Sponsored Messages** | TL (`messages.getSponsoredMessages`) | HL (`SponsoredMessageManager`) | `[x]` | `[x]` | Both wired behind default-on `sponsored-messages` feature (`COMPLIANCE.md`). |
| **Stories** | TL (`stories.*`) | HL (`StoryManager`) | `[ ]` | `[ ]` | Not wired in either adapter. |
| **Calls, Group Calls & Live Streams** | TL (`phone.*`) | HL (`CallManager`, `GroupCallManager` + `tde2e`) | `[ ]` | `[ ]` | Not wired in either adapter (external WebRTC/`tgcalls` also needed). |
| **Translation & Voice Transcription** | TL (`messages.translateText`, `transcribeAudio`) | HL (`TranslationManager`, `TranscriptionManager`) | `[ ]` | `[ ]` | Not wired in either adapter. |
| **Payments, Stars, Gifts, TON Wallet, Passport, Business** | TL (`payments.*`, `account.*`, `fragment.*`) | HL (`StarManager`, `StarGiftManager`, `TonWalletManager`, `SecureManager`, `BusinessManager`) | `[ ]` | `[ ]` | Not wired in either adapter. |
| **Downloads, Cache & Storage Stats** | HL (`transfers`, opt-in `cdn`) | HL (`DownloadManager`, `StorageManager`) | `[x]` | `[x]` | `tgrs-engine` supports resumable downloads, file-ref refresh, and opt-in SHA-256 verified CDN downloads (`--features cdn`). |
| **Live Update Coverage** | HL (`desktop-updates`) + `UpdatesReceiver` | Full domain `Update` stream | `[x]` | `[x]` | Both reconcile messages, edits, deletions, read state, reactions, typing, drafts, dialog pins/reorder, folder moves, peer blocks, chat titles, and forum topic pin/read/mute. |

---

## Part II — Comprehensive `tdesktop` (`v7.5.4+`) vs. `tgrs` Feature Matrix

### 1. Account, Authentication & Security

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Welcome / Intro landing screen | `intro/intro_start.cpp` | `—` | `—` | `[x]` | `[x]` | `[ ]` | TUI uses CLI stdin auth before starting UI. |
| Phone number sign-in + country picker & formatting | `intro/intro_phone.cpp`, `countries/` | `[x]` | `[x]` | `[x]` | `[x]` | `[~]` | Full searchable country picker & formatting in all 4 GUIs (`tgrs-core::countries`); TUI prompts plain phone on stdin. |
| QR code sign-in + switch QR ↔ Phone | `intro/intro_qr.cpp` | `[x]` | `[~]` | `[x]` | `[x]` | `[~]` | `tgrs-tdlib` sets `leaves_qr = false` (no back-to-phone while QR active); TUI renders Unicode half-block QR on stdin. |
| Login code entry + resend via SMS / call | `intro/intro_code.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[~]` | SMS resend button wired in all 4 GUIs; TUI stdin has no resend action. |
| Email login / email verification code | `intro/intro_email.cpp`, `window/window_setup_email.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in both backends (`account.sendVerifyEmailCode` + `account.verifyEmail` in `tgrs-engine`). |
| 2FA cloud password sign-in (SRP + hint + mask toggle) | `intro/intro_password_check.cpp` | `[x]` | `[x]` | `[x]` | `[~]` | `[x]` | **`tgrs-xilem` gap**: 2FA input is unmasked and has no eye toggle (`rune`/`gpui` mask + eye toggle; TUI masks `*`). |
| New account sign-up (first & last name) | `intro/intro_signup.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in all layers (Terms of Service acceptance popup not shown). |
| Back navigation across sign-in steps | `intro/intro_widget.cpp` | `[x]` | `[~]` | `[x]` | `[x]` | `[ ]` | `tgrs-tdlib` cannot leave QR; TUI stdin has no back step. |
| Passkeys / WebAuthn sign-in & management (incl. Bluetooth caBLE) | `webauthn/`, `settings/sections/settings_passkeys.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Multi-account support (3 free / 6 Premium, switcher, tray, `Ctrl+1..6`) | `main/main_domain.cpp`, `window/window_main_menu.cpp`, `tray_accounts_menu.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Single session per `database_dir` (workaround: separate `--config`). |
| Logout command & Logout options dialog | `window/window_logout_box.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[~]` | CLI `logout` subcommand plus in-UI 2-step confirmed **Log out** in Settings (`tgrs-app::session`); full `tdesktop` Logout options dialog (Add account / Passcode / Clear cache / Change phone) not yet built. |
| Local Passcode lock + Auto-lock timer (`Ctrl+L`) | `settings/sections/settings_local_passcode.cpp`, `boxes/auto_lock_box.cpp`, `window/window_lock_widgets.cpp` | `—` | `—` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end (`tgrs` only encrypts DB key in OS keychain). |
| 2FA Cloud Password management (set, change, remove, hint, recovery & login email) | `settings/cloud_password/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end (only sign-in check is implemented). |
| Active Sessions / Devices (list, terminate one/all, unconfirmed alerts, confirm) | `settings/sections/settings_active_sessions.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Both map `device_kind` (`Phone`/`Browser`/`Computer`), `is_password_pending`, `location`, and `online` status; neither supports renaming device, auto-terminate inactivity TTL, or per-session calls/secret-chat toggles yet. |
| Connected Websites (list & disconnect) | `settings/sections/settings_websites.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Account Self-Destruct TTL (if away for 1/3/6/12/18/24 months) | `settings/sections/settings_privacy_security.cpp` (`privacy/self_destruct`) | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Global Auto-Delete Timer for new chats | `settings/sections/settings_global_ttl.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Opt-in behind `--features timed-ttl` (`#49`): per-chat auto-delete, global default auto-delete, account self-destruct TTL, timed mute, and `Seen by`. |
| Change phone number & phone validation prompts | `settings/sections/settings_information.cpp`, `settings_main.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Frozen / banned account handling | `boxes/phone_banned_box.cpp`, `showFrozenError` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Local database encryption via OS keychain | `storage/localstorage.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-tdlib` uses SQLCipher; `tgrs-engine` seals `auth_keys` and all cached tables (`chats`, `users`, `topics`, `messages`, `send_queue`) with per-row AAD `ChaCha20-Poly1305` across `rusqlite` and `turso`. |
| Unofficial client disclosure & `recover@telegram.org` | `—` *(tgrs-specific)* | `—` | `—` | `[x]` | `[x]` | `[x]` | Required by Telegram API Terms §2.1 & §2.3 (`Terms: COMPLIANCE.md`). |

### 2. Profile, Contacts & Privacy

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| View own & peer profiles (name, username, phone, bio, status, birthday) | `info/profile/*` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Both populate `bot_description`, `birthdate`, basic-group `members`, `is_forum`, and active usernames. |
| Edit own First Name, Last Name, Bio, editable Username | `settings/sections/settings_information.cpp`, `boxes/username_box.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired end-to-end (field-by-field editor). |
| Collectible / Fragment usernames (toggle, reorder) | `boxes/peers/edit_peer_usernames_list.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Displayed read-only in TDLib; cannot toggle/reorder. |
| Upload / change / delete profile photo, video, or emoji avatar; browse photo gallery | `info/userpic/`, `api/api_peer_photo.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Edit Birthday & birthday contact suggestions | `settings/sections/settings_information.cpp`, `history/view/media/history_view_birthday_suggestion.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Read-only display in TDLib only. |
| Personal channel on profile | `settings/sections/settings_information.cpp` (`edit/channel`) | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Profile accent color, background emoji & Emoji Status | `boxes/peers/edit_peer_color_box.cpp`, `info/profile/info_profile_emoji_status_panel.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Saved Music on profile | `info/saved/info_saved_music_widget.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Shareable profile QR code & phone number spoiler toggle | `info/profile/info_profile_qr_link.cpp`, `info_profile_phone_menu.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Contacts list (`Ctrl+J`), Add / Edit / Delete / Share contact | `boxes/contacts_box.cpp`, `boxes/add_contact_box.cpp`, `boxes/peers/edit_contact_box.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Opt-in behind `--features contacts` (`#50`). |
| Contact personal notes (`My Notes`) & suggest userpic/birthday to contact | `history/view/media/history_view_userpic_suggestion.cpp`, `window_peer_menu_contact.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Find user / group / channel by `@username` or `t.me/` link | `api/api_peer_search.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired (`FindChat` overlay / `n` in TUI). |
| Block / Unblock user & view Blocked Users list | `settings/sections/settings_blocked_peers.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Both backends paginate all blocked peers (>100) and resolve user/group/channel titles. |
| Privacy rules (9 core: Last Seen, Phone, Find by Phone, Photo, Bio, Birthday, Forwards, Calls, Invites) | `settings/sections/settings_privacy_security.cpp`, `boxes/edit_privacy_box.cpp` | `[x]` | `[x]` | `[~]` | `[~]` | `[~]` | Both backends fetch & save all 9 rules with user/chat exceptions. In `tgrs-app`, exceptions can only add/remove the currently open private chat's user (no general user/group picker). |
| Extended Privacy rules (Voice Messages, Messages/Non-Contacts/Paid Stars, P2P Calls, Gifts, Saved Music) | `settings/sections/settings_privacy_security.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Hide Read Time (`show_read_date`) | `settings/sections/settings_privacy_security.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in both backends (`account.setGlobalPrivacySettings`). |
| Auto-archive & mute new non-contact chats | `settings/sections/settings_privacy_security.cpp` (`privacy/archive_and_mute`) | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Sensitive content filter toggle, Clear payment/shipping info, Suggest frequent contacts, File open confirmations | `settings/sections/settings_privacy_security.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |

### 3. Window Shell, Layout, Multi-Window & Navigation

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2-column layout (Sidebar + Chat) | `mainwidget.cpp`, `window/window_columns.cpp` | `—` | `—` | `[x]` | `[x]` | `[x]` | Full pane ordering & visibility customizable via `theme.toml` `[panels]`. |
| Persistent 3rd column (Right Info Panel) & centered modal overlays | `info/info_wrap_widget.cpp` | `—` | `—` | `[x]` | `[x]` | `—` | Configurable via `[panels.info] mode = "modal" \| "panel"` (`modal` keeps Profile in 3rd col & non-profile overlays centered). |
| Interactive resizable panel splitter (`ResizeArea`) | `ui/resize_area.h` | `—` | `—` | `[ ]` | `[ ]` | `[x]` | All 4 GUIs have fixed widths from `theme.toml`; TUI supports keyboard resizing (`Alt+Arrows`). |
| Vertical / Horizontal Folders Rail | `window/window_filters_menu.cpp`, `settings_folders.cpp` | `—` | `—` | `[x]` | `[x]` | `[~]` | Vertical rail in all 4 GUIs (side/order configurable via `theme.toml`); TUI cycles folders via `[`/`]`. Horizontal top-bar mode not wired. |
| Forum topics sub-column + compact chat avatar strip | `dialogs/dialogs_main_list.cpp` | `—` | `—` | `[x]` | `[~]` | `[x]` | `topics_avatar_strip` wired in all 4 GUIs (`tgrs-xilem` strip is initials-only); TUI uses a separate side pane. |
| Multi-window / separate chat, archive & news windows (`Ctrl+Click`, restore windows, `Ctrl+Shift+T`, `Ctrl+Shift+W`) | `window/window_separate_id.cpp`, `window_saved_windows.cpp` | `—` | `—` | `[ ]` | `[ ]` | `—` | Single-window only across all GUIs. |
| Chat preview peek (`Ctrl+]`) | `window/window_chat_preview.cpp`, `history/view/history_view_chat_preview.cpp` | `—` | `—` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |
| Main Menu drawer (Profile, Bots, Create Group/Channel, Contacts, Calls, Saved, Wallet, News, Settings, Night Mode, Version) | `window/window_main_menu.cpp` | `—` | `—` | `[~]` | `[~]` | `[~]` | `Overlay::MainMenu` exposes My Profile, Saved Messages, Search All Chats, Find `@username`, Downloads, Settings. Missing Create Group/Channel, Contacts, Calls, Wallet, News, Night Mode toggle, Accounts accordion. |
| Pull-to-next-unread-channel | `history/history_view_pull_to_next_channel.cpp` | `—` | `—` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| `tg://` & `t.me/` deep links router (settings, proxies, themes, folders, invites, messages, phones, gifts) | `core/deep_links/*`, `core/local_url_handlers.cpp` | `[ ]` | `[ ]` | `[~]` | `[~]` | `[~]` | Only `t.me/<username>` lookup in `FindChat` and opening links externally via OS handler. |
| Top bar promo / action suggestions (birthday, unconfirmed auth, userpic, low credits, auctions) | `dialogs/suggestions/*`, `dialogs/dialogs_top_bar_suggestion.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Only unconfirmed sign-in alerts shown in status/toast (`NewSignIn`). |
| Adaptive narrow / single-column responsive layout | `window/window_adaptive.cpp` | `—` | `—` | `[ ]` | `[ ]` | `[ ]` | Fixed multi-panel layout; no narrow-window single-column stack switching. |

### 4. Chat List, Folders, Archive, Saved Messages, Communities & News

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Virtualized chat list with avatars, online dot, unread/muted/`@` badges, draft prefix, read receipts | `dialogs/dialogs_inner_widget.cpp`, `dialogs_row.cpp` | `[~]` | `[x]` | `[x]` | `[~]` | `[x]` | `tgrs-engine` doesn't paginate past 100 chats or update unread mention counts live; `tgrs-xilem` renders initials-only avatars. |
| Pin / Unpin chats & Reorder pinned chats | `dialogs/dialogs_pinned_list.cpp` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-engine` writes pins/order but doesn't process live `UpdateDialogPinned` from other devices. |
| Mute / Unmute chat (forever vs timed: 1h / 8h / 2d / custom) | `menu/menu_mute.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Only mute forever / unmute toggle; no timed mute durations. |
| Archive / Unarchive chat & Archive settings (keep archived, show in menu vs list, collapse/expand) | `dialogs/dialogs_archive_slide.cpp`, `window/window_peer_menu.cpp` | `[~]` | `[x]` | `[~]` | `[~]` | `[~]` | Archive/unarchive works (`tgrs-engine` misses live `UpdateFolderPeers`); no archive behavior settings or collapsible top row. |
| Mark chat read / unread | `menu/menu_mark_as_read.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in both backends (`tgrs-engine` also clears unread mentions via `messages.readMentions`). |
| Clear chat history (self / everyone) & Leave / Delete chat | `window/window_peer_menu.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in both backends (basic groups leave via `messages.deleteChatUser`, channels via `channels.leaveChannel`). |
| Right-click chat context menu | `dialogs/dialogs_inner_widget.cpp`, `window/window_peer_menu.cpp` | `—` | `—` | `[x]` | `[~]` | `[x]` | `tgrs-xilem` renders context menu in `Panel::Info` instead of cursor popover. |
| Bulk multi-chat selection & batch actions | `dialogs/dialogs_selection.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Dialog quick actions (hover/swipe button for pin/mute/archive/read/delete) | `dialogs/dialogs_quick_action.cpp` | `—` | `—` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Built-in folder filters (`All`, `Unread`, `Personal`, `Groups`, `Channels`, `Archived`) | `dialogs/dialogs_widget.cpp` | `—` | `—` | `[x]` | `[x]` | `[x]` | Client-side filters over loaded `Main`/`Archive` lists. |
| Server-synced Custom Chat Folders (create, edit, delete, reorder, include/exclude rules, folder tags, shareable invite links) | `settings/sections/settings_folders.cpp`, `boxes/filters/*`, `api/api_chat_filters.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end (`Store::set_chat_positions` ignores `TdChatList::Folder`). |
| Saved Messages chat (`Ctrl+0`) | `data/data_saved_messages.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Opens self chat; no Saved Messages sublists ("View as Chats") or message Tags. |
| Saved Messages sublists ("View as Chats") & Saved Message Tags | `info/saved/info_saved_sublists_widget.cpp`, `history_view_self_forwards_tagger.cpp`, `dialogs_search_tags.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Communities (grouped chats, manage community, join requests) | `dialogs/dialogs_community_*`, `boxes/peers/community_box.cpp`, `info/community/` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Telegram News Feed (channels feed, interests, hidden channels, translate) | `dialogs/dialogs_news_*`, `settings/sections/settings_news.cpp`, `api/api_news_feed.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Local chat list filter search | `dialogs/dialogs_widget.cpp` | `—` | `—` | `[x]` | `[x]` | `[x]` | Fuzzy search via `nucleo-matcher` (`Ctrl+K`). |
| Cross-chat global message search | `dialogs/dialogs_inner_widget.cpp`, `api/api_messages_search.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in all 5 frontends (`tgrs-engine` adds offline SQLite substring fallback). |
| Global search tabs (Channels / Discover, Apps, Public Posts, Global Media, Downloads, Hashtags) | `dialogs/dialogs_search_posts.cpp`, `dialogs_search_tags.cpp`, `info/global_media/` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Only flat message search + `@username` lookup exist. |
| In-chat message search + Search by Sender + Search by Date calendar | `history/view/controls/history_view_compose_search.cpp`, `dialogs_search_from_controllers.cpp`, `data_search_calendar.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Text search + click-to-jump works (`Ctrl+F`); **no** filter by sender or date calendar. |

### 5. Chat Timeline, Message Interactions & Context Menu

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Virtualized timeline + load older & newer history | `history/view/history_view_list_widget.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Bounded 500-msg sliding window in `OpenChatMessageStore`. |
| Date separator pills & Unread messages divider | `history_view_service_message.cpp`, `history_view_element.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Driven by `last_read_inbox_message_id`. |
| Consecutive message grouping, asymmetric corners & bubble tails | `history/view/history_view_message.cpp` | `—` | `—` | `[x]` | `[x]` | `[x]` | Configurable `group_window_secs` & `bubble_tails` in GUIs; TUI honors `[chat] group_window_secs` from `theme.toml`. |
| Incoming group sender avatar beside last grouped bubble | `history/view/history_view_message.cpp` (`msgPhotoSize = 33px`) | `—` | `—` | `[~]` | `[~]` | `—` | **Initials-only** in all 4 GUIs (`MessageVm` has no sender avatar photo path). |
| Inline text selection (drag, double-click word, triple-click all) & `Ctrl+C` | `history/view/history_view_copy_selection.cpp` | `—` | `—` | `[x]` | `[x]` | `[ ]` | Works in all 4 GUIs; TUI copies whole message(s) only. |
| Multi-select messages (`Ctrl+Click`, drag across rows, `v` in TUI) + action bar (Forward/Copy/Delete) | `history/view/history_view_top_bar_widget.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | GUI header bar deletes for everyone; no bulk "Send Now" (no scheduled msgs). |
| Double-click message row to quick-reply / quick-react | `history/view/history_view_quick_action.cpp` | `—` | `—` | `[~]` | `[~]` | `[ ]` | Double-click quick-reply wired in all 4 GUIs; configurable quick-react / hover corner buttons missing. |
| Clickable reply quote -> jump & highlight + Reply-return stack (`↩` / `Ctrl+Click` `↓`) | `history_view_reply.cpp`, `history_view_corner_buttons.cpp` | `[x]` | `[x]` | `[x]` | `[~]` | `[~]` | `tgrs-xilem` omits `Ctrl+Click` force-bottom on corner button; TUI has jump-to-reply without return stack button. |
| Quote & Reply (selected text fragment) | `history_view_rich_quote.cpp`, `history_view_context_menu.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[ ]` | All 4 GUIs expose "Quote & Reply" in context menu, but `TdMessageReplyTo` does not pass Telegram's native `InputTextQuote` (prefixes plain text or replies without server quote metadata). |
| Reply to message in another chat / Reply to Story / Reply to Poll option / Checklist item | `history_view_reply.cpp`, `api_forward_reply.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Story reply reference displayed read-only; cannot compose cross-chat/story/poll/checklist replies. |
| Pinned message strip under header + Pinned list drawer + Pin/Unpin | `history_view_pinned_bar.cpp`, `history_view_pinned_section.cpp` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-engine` caps pinned fetch at 50; no "Pin silently / for both sides" prompt. |
| Floating corner buttons (`↓`/`↩` + unread badge, `@` unread mentions, unread reactions `♥`) | `history_view_corner_buttons.cpp` | `[x]` | `[x]` | `[~]` | `[~]` | `[~]` | `↓`/`↩` & `@` wired in both backends (`tgrs-xilem` lacks `Ctrl+Click`); unread reactions corner button missing. |
| Forwarded-from header & Forward picker (multi-select, hide sender, hide caption, to forum topic) | `history_view_message.cpp`, `boxes/share_box.cpp` | `[x]` | `[x]` | `[~]` | `[~]` | `[~]` | Single/multi forward + "Hide sender name" (`send_copy`) and `Forwarded from <origin>` headers wired in all frontends (incl. TUI). Missing: hide caption, pick destination forum topic, forward comment. |
| Edit message text / caption & Replace sent media | `api/api_editing.cpp`, `history_view_compose_media_edit_manager.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Edit text & caption works (`tgrs-engine` drops Markdown & clobbers media locally until reload); replacing media file/photo is missing. |
| Delete messages (for me / for everyone) | `boxes/delete_messages_box.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in all layers. |
| Copy message link (supergroups & channels) | `history_view_context_menu.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in all layers. |
| Copy image / Save image / Save file / Copy filename / Show in folder | `history_view_context_menu.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | `SaveMedia` downloads to `download_dir`; missing Copy image to clipboard, Copy filename, Save-As dialog, and Show in folder. |
| Report message / chat (multi-step reason & text) | `boxes/report_messages_box.cpp`, `api/api_report.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired in both backends (`messages.report` with option tokens, comment, and message-id retry). |
| Translate single message & Full-chat auto-translate bar | `boxes/translate_box.cpp`, `history_view_translate_bar.cpp`, `history_translation.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Fact-checks (display & edit) | `data/components/factchecks.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Channel post view count, author signature, & "Comments (N)" footer button | `history_view_reply_button.cpp`, `api/api_views.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Message Read-By member list (small groups) | `history_view_context_menu.cpp` (`read_metrics`) | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Sponsored messages (display, view/click reporting, disclosure, hide/Premium) | `menu/menu_sponsored.cpp`, `boxes/about_sponsored_box.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Wired behind default-on `sponsored-messages` (`Terms: COMPLIANCE.md`), including interactive CTA (`O`) and disclosure (`I`) in TUI. |
| Disappearing / View-once media & per-chat Auto-Delete timer (`menu_ttl`) | `chat_helpers/ttl_media_layer_widget.cpp`, `menu/menu_ttl.cpp`, `boxes/self_destruction_box.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Incoming `ttl_period` expiry & view-once phone redirect handled (`Terms: COMPLIANCE.md`); setting per-chat auto-delete timer or sending TTL media is missing. |
| Content protection / Disable Sharing in private chats & Request Enable Sharing | `history/view/media/history_view_no_forwards_request.cpp`, `core/core_screenshot_protection.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Enforces `can_be_forwarded` on outgoing forwards (`Terms: COMPLIANCE.md`); private-chat Disable Sharing toggle & OS screenshot protection missing. |
| Message right-click context menu & icons | `history/view/history_view_context_menu.cpp` | `—` | `—` | `[x]` | `[~]` | `[x]` | Cursor popup + icons in `rune`/`gpui`; `tgrs-xilem` renders in `Panel::Info`. |

### 6. Rich Text Entities, Formatting & Message Content Types

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Bold, Italic, Underline, Strikethrough | `api/api_text_entities.cpp` | `[ ]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-engine` ignores `m.entities` on receive and sends `entities: None` on send. |
| Inline `code` & Fenced `pre` code blocks (language label, syntax highlighting, per-block Copy) | `api/api_text_entities.cpp`, `core/core_syntax_highlighting.cpp` | `[ ]` | `[~]` | `[~]` | `[~]` | `[~]` | TDLib renders monospace style & message-level `CopyCode` menu action; **no** syntax highlighting, language badge, or per-block Copy button. |
| Text Spoilers (obscured + click-to-reveal) | `api/api_text_entities.cpp` | `[ ]` | `[x]` | `[x]` | `[x]` | `[x]` | Works in GUIs and TUI (`░` masked, toggle with `S` or message menu) when backend provides entities. |
| Blockquotes & Expandable/Collapsible Blockquotes | `api/api_text_entities.cpp` | `[ ]` | `[~]` | `[~]` | `[~]` | `[~]` | Rendered as `dim` text; no quote bar border or collapsible expand/collapse toggle. |
| URLs, Custom TextUrls, Emails, Phones, Mentions, MentionNames, Hashtags, Cashtags, BotCommands | `api/api_text_entities.cpp` | `[ ]` | `[~]` | `[~]` | `[~]` | `[~]` | Styled in TDLib, **not individually clickable inline** in text (links open via `link_card`, `bare_link`, or `OpenLink` menu; mentions/hashtags/bot commands not clickable). |
| Custom Emoji entities, FormattedDate, BankCard, TonAddress | `api/api_text_entities.cpp`, `history_view_custom_emoji.cpp` | `[ ]` | `[~]` | `[ ]` | `[ ]` | `[ ]` | `tgrs-tdlib` parses `BankCard`/`TonAddress` as links; Custom Emoji & FormattedDate entities are not rendered. |
| Photos, Videos, Animations (GIF), Audio, Voice, VideoNote, Documents | `history/view/media/*` | `[x]` | `[x]` | `[x]` | `[~]` | `[x]` | Inline thumbnails + external open (`Policy: DECISIONS.md`). `tgrs-xilem` photo previews aren't clickable; no audio waveforms, video duration overlays, or media spoilers. |
| Stickers (static WebP, animated TGS/Lottie, video WebM) | `history_view_sticker.cpp`, `chat_helpers/stickers_lottie.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Static/thumbnail bare sticker bubbles render; TGS/Lottie & WebM stickers do not animate in timeline. |
| Grouped Media Albums (collage grid layout) | `history/view/media/history_view_media_grouped.cpp`, `ui/grouped_layout.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `media_album_id` not stored; each album item renders as a separate message bubble. |
| WebPage rich link preview cards | `history/view/media/history_view_web_page.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Large/square thumbnail cards in GUIs; compact `▎` header & description lines in TUI. |
| Instant View (IV) rich articles & IV Editor | `iv/*`, `iv/editor/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Interactive Polls & Quizzes (vote, retract, close, add option, results, media in polls) | `history_view_poll.cpp`, `boxes/create_poll_box.cpp`, `info/polls/`, `poll/` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Interactive Checklists / To-Do Lists | `history_view_todo_list.cpp`, `boxes/edit_todo_list_box.cpp`, `api/api_todo_lists.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Locations, Live Locations & Venues (map preview & picker) | `history_view_location.cpp`, `history_location_manager.cpp`, `data/components/location_pickers.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Contact cards (display & add contact) | `history_view_contact.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Animated Dice / Darts / Slot Machine & Large Animated Emoji | `history_view_dice.cpp`, `history_view_slot_machine.cpp`, `history_view_large_emoji.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Games, Invoices, Giveaways, Paid Media, Gifts, Suggested Posts, Welcome Messages, Streamed Bot Drafts, Theme Documents | `history/view/media/*`, `history_streamed_drafts.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end (rendered as empty/unsupported/`[service]`). |
| Call / Video Chat history service messages | `history_view_call.cpp` | `[ ]` | `[~]` | `[~]` | `[~]` | `[~]` | `tgrs-tdlib` formats text lines for calls/video chats; `tgrs-engine` shows `[service]`. |

### 7. Composer, Attachments, AI Compose, Scheduling & Voice Recording

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Multiline composer (`Enter` send / `Shift+Enter` newline, configurable `Ctrl+Enter`) | `history/view/controls/history_view_compose_controls.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Works in all 5 frontends; configurable `Ctrl+Enter` to send toggle missing. |
| `Up` arrow in empty composer edits last own message | `history_view_compose_controls.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Works in all GUIs and TUI (`EditLastOwn`). |
| Formatting shortcuts (`Ctrl+B/I/Shift+X/M/P`) & Markdown parse | `ui/widgets/fields/input_field.cpp` | `[ ]` | `[x]` | `[x]` | `[~]` | `[ ]` | Selection-aware in `rune`/`gpui`; `tgrs-xilem` wraps whole composer (`format_all`); `tgrs-engine` ignores Markdown on send. Missing `Ctrl+U` (underline), `Ctrl+Shift+N` (clear), create-link, blockquote shortcut, Rich Paste toast, Rich Article Editor. |
| Reply / Edit / Forward banner above composer | `history_view_forward_panel.cpp`, `history_view_rich_draft_preview.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Restores draft on edit cancel; no inline forward-options panel in composer. |
| WebPage preview controls in composer (disable, above/below, small/large) | `history/view/controls/history_view_webpage_processor.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Cloud draft sync (save on switch + live cross-device updates) | `history_view_compose_draft_writer.cpp` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-engine` saves drafts but ignores incoming `UpdateDraftMessage`. |
| Send silently toggle & right-click Send menu (`Menu::Send`) | `menu/menu_send.cpp` | `[ ]` | `[x]` | `[x]` | `[x]` | `[~]` | **`tgrs-engine` bug**: hardcodes `silent: false` on text, files, inline sends! TUI has `ToggleSilent` keybind (no `Menu::Send`). |
| Scheduled messages (date/time, "Send when online", repeat, Scheduled section) | `history_view_schedule_box.cpp`, `history_view_scheduled_section.cpp` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Opt-in behind `--features scheduled-messages` (`#51`); also includes local Message Stash (`Ctrl+S`). |
| Message Stash / Queue (`Ctrl+S`) | `history/view/controls/history_view_compose_stash.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Message Effects on send | `menu/menu_send.cpp`, `data_message_reactions.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Send As selector (personal profile / channel / anonymous admin) | `history/view/history_view_top_peers_selector.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Attach files (OS portal + Send as Photos vs Files + caption + albums up to 10) | `boxes/send_files_box.cpp` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | **`tgrs-engine` gaps**: no albums, drops filenames/MIME, breaks photo/file split. TUI adds built-in `FileUploadExplorer`. Missing: album reorder (`album_order_box`), media spoiler on send, TTL/view-once on send, folder zip packing, rename file before send. |
| Drag-and-drop files onto window | `history/view/history_view_drag.cpp` | `—` | `—` | `[x]` | `[~]` | `[x]` | Window-wide in `rune`/`gpui`; X11-only in `xilem`; bracketed paste paths in TUI (Unix). |
| Clipboard image & file paste (`Ctrl+V`) | `history_view_compose_controls.cpp` | `—` | `—` | `[x]` | `[x]` | `[x]` | Wayland data-control (Linux) + Win32 clipboard (Windows); JXL auto-converted to JPEG on `SendAs::Photos`. |
| Voice & Video message recording (hold/lock, pause/cut/trim, live dictation) | `history/view/controls/history_view_voice_record_*`, `media/audio/media_audio_capture.cpp`, `speech/` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Compose with AI / AI Rewrite & Tones | `boxes/compose_ai_box.cpp`, `api/api_compose_with_ai.cpp`, `history_view_compose_ai_*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Autocomplete popups (`@mention`, `#hashtag`, `/command`, `:emoji`, `/quick_reply`) | `chat_helpers/field_autocomplete.cpp`, `emoji_suggestions_widget.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end (only `@bot <query>` inline mode exists). |
| Spellchecker & custom dictionaries | `chat_helpers/spellchecker_common.cpp`, `boxes/dictionaries_manager.cpp` | `—` | `—` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| External `$EDITOR` composition / edit | `—` *(tgrs TUI-specific)* | `—` | `—` | `—` | `—` | `[x]` | Available in `tgrs-ratatui`. |

### 8. Media Viewer, Streaming Player, Photo/Video Editor, Stickers & Storage

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| In-app Media Lightbox (zoom, rotate, album strip, streaming video, PiP, fullscreen, OCR & translate) | `media/view/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | **`Policy: DECISIONS.md`** — strictly external open via XDG portal (`ashpd`) / Windows `ShellExecuteExW`. |
| In-app Audio & Video Streaming Player (top bar, playlist, speed 0.5x–2.5x, floating round player, media keys) | `media/player/*`, `media/streaming/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | **`Policy: DECISIONS.md`** — delegates to external player. |
| Photo & Video Editor (crop, rotate, draw, text, stickers, enhance, trim timeline, audio track, custom video cover, GIF editor) | `editor/*`, `history_view_video_cover_uploader.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |
| Voice / Video Message Transcription (cloud Premium + on-device local speech recognition) | `api/api_transcribes.cpp`, `speech/*`, `settings/sections/settings_dictation.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Tabbed Emoji / Stickers / GIFs Picker | `chat_helpers/tabbed_selector.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | `rune`/`gpui` open anchored popover; `tgrs-xilem` hijacks `Panel::Info`; TUI has sticker grid popup. **Limitations**: Emoji tab has only 32 hardcoded emojis (no full Unicode/search/skin tones/Custom Emoji); GIF tab has 10 hardcoded `@gif` chips (no saved GIFs); Stickers broken in `tgrs-engine`. |
| Sticker Pack management (install, archive, reorder, favorites, search trending, Sticker Pack Creator) | `settings/sections/settings_stickers.cpp`, `boxes/sticker_creator_box.cpp`, `sticker_pack_creator_box.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Read-only installed/recent list in `tgrs-tdlib` only. |
| Custom notification ringtones | `boxes/ringtones_box.cpp`, `api/api_ringtones.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Auto-download settings (per Private/Groups/Channels × Photo/Video/File/Voice/Round/Music/GIF size limits) | `boxes/auto_download_box.cpp`, `data/data_auto_download.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Global `[media] auto_download_previews` & `max_preview_size_mb` in `config.toml` only (no per-scope/per-type UI). |
| Download path ("Ask every time" / default / temp) & Show in folder | `boxes/download_path_box.cpp` | `—` | `—` | `[~]` | `[~]` | `[~]` | `[app] download_dir` in `config.toml`; no "Ask every time" save dialog or "Show in folder". |
| Unified Downloads manager (pause, resume, cancel, prioritize, persist across restarts, uploads) | `info/downloads/*`, `data/data_download_manager.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Live downloads list with Pause/Resume/Cancel/Open/Clear finished; no priorities, uploads list, or restart persistence. |
| Local Storage & Cache management (per-chat breakdown, per-type clear, size/age sliders) | `settings/sections/settings_local_storage.cpp` | `[x]` | `[x]` | `[~]` | `[~]` | `[~]` | Per-chat breakdown + Clear All / Clear Chat wired; size/age auto-trim via `config.toml` (`[media]`), no per-media-type breakdown or UI sliders. |

### 9. Reactions & Interactive Effects

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Quick reaction strip in message context menu & clickable reaction pills | `history/view/reactions/*` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-engine` unreact clears all user reactions and drops custom/paid reactions. |
| Full Reaction Picker (chat-allowed reactions + search) | `history_view_reactions_selector.cpp` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-engine` returns hardcoded 6 emojis instead of querying chat-allowed reactions. |
| Custom Emoji reactions & Multi-reactions (Premium) | `history/view/reactions/*` | `[ ]` | `[~]` | `[~]` | `[~]` | `[~]` | `tgrs-tdlib` renders custom reaction counts with star icon; cannot pick/send custom emoji reactions. |
| Paid Star reactions | `history_view_paid_reaction_toast.cpp`, `payments/payments_reaction_process.cpp` | `[ ]` | `[~]` | `[~]` | `[~]` | `[~]` | `tgrs-tdlib` displays `⭐` count read-only; cannot send paid reactions. |
| Who-reacted list (`info/reactions_list/`) | `info/reactions_list/`, `api/api_who_reacted.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Reaction notification settings | `settings/sections/settings_notifications_reactions.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Animated emoji interactions (tap-to-sync effects in 1:1 chats) | `history_view_emoji_interactions.cpp`, `chat_helpers/emoji_interactions.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |

### 10. Groups, Forums, Channels & Administration

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Read & send messages in groups, channels & forum topics | `history/` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-engine` fails to detect forum chats (`SupergroupRecord.is_forum` never populated). |
| Create Group, Create Channel, Convert basic group -> supergroup | `window/window_main_menu.cpp`, `boxes/peers/add_participants_box.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Edit Group / Channel info (title, description, photo/video, public/private, usernames, linked discussion, reactions allowlist, sign messages, content protection, history visibility, anti-spam, slow mode, topics toggle, hide members) | `boxes/peers/edit_peer_info_box.cpp`, `edit_peer_type_box.cpp`, `edit_peer_reactions.cpp`, `edit_discussion_link_box.cpp`, `toggle_topics_box.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Members list (full paginated roster, search, Admin/Owner badges, custom titles, member tags) | `info/members/`, `boxes/peers/edit_participants_box.cpp`, `edit_tag_control.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Shows up to 24 basic-group members (TDLib only; empty in `tgrs-engine`) or up to 16 recent senders in supergroups; no full roster, search, or tags. |
| Add / Remove / Ban / Restrict members, granular permissions, bulk moderation, transfer ownership | `boxes/peers/edit_participant_box.cpp`, `edit_peer_permissions_box.cpp`, `boxes/moderate_messages_box.cpp`, `channel_ownership_transfer.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Invite Links (primary, named, expiring, limited, approval-required, Star-subscription + QR) & Join Requests | `boxes/peers/edit_peer_invite_links.cpp`, `info/requests_list/`, `history_view_requests_bar.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Recent Actions / Admin Log with filters | `history/admin_log/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Forum Topics viewing & switching | `dialogs/`, `data/data_forum_topic.cpp` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | Works in `tgrs-tdlib`; broken detection & missing snippets/drafts in `tgrs-engine`. |
| Forum Topics management (create, edit title/icon, close/reopen, pin, delete, copy link, per-topic notifications, View as Messages) | `boxes/peers/edit_forum_topic_box.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Channel Discussions & Comments threads | `data/data_replies_list.cpp`, `history_view_reply_button.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Direct Messages to Channels (Monoforums) & per-message Star fee | `window/window_peer_menu.cpp` (`monoforum`, `charge_fee`) | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Channel / Group Statistics & Charts, Boosts, Giveaways, Ad Revenue / Earnings, Suggested Posts | `info/channel_statistics/*`, `statistics/*`, `api/api_statistics.cpp`, `api_earn.cpp`, `api_suggest_post.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Shared Media browser (Photos, Videos, Files, Links, Music, Voice, GIFs) | `info/media/*` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | All 7 tabs paginated (50/page) in Profile overlay (missing grid zoom & voice filter). |
| Common Groups & Similar Channels | `info/common_groups/`, `info/similar_peers/`, `history_view_similar_channels.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |

### 11. Calls, Video Chats & Live Streams

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1-on-1 E2EE Voice & Video Calls (emoji fingerprint, screen share, signal bars, call rating) | `calls/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end (needs WebRTC/`tgcalls` + signaling). |
| Call History list & Audio/Camera device settings | `calls/calls_box_controller.cpp`, `settings/sections/settings_calls.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |
| Group Voice/Video Chats & E2EE Conference Calls (`tde2e`: join as, raise hand, volume, screen share, record, invite links, in-call messages & Star comments) | `calls/group/*`, `tde2e/*`, `history_view_group_call_bar.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |
| Channel Live Streams (RTMP/OBS server + key, HLS/unified listener playback) | `calls/group/calls_group_rtmp.cpp`, `calls/broadcast/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |

### 12. Stories

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Stories strip in chat list & profile; Story viewer (playback, seek, reactions, replies, reposts, viewers, stealth mode, interactive areas) | `media/stories/*`, `info/stories/*`, `data/data_stories.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |
| Publish & Edit Stories (drafts, privacy lists, 6h–48h expiry, channel stories) | `boxes/send_story_box.cpp`, `story_drafts_box.cpp`, `story_privacy_box.cpp`, `editor/editor_story_areas.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |
| Profile Stories archive & pinned stories | `info/stories/` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |

### 13. Bots, Inline Mode, Mini Apps & Bot Management

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Send/receive plain messages with bots | `history/` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Standard chat flow works. |
| Inline bots (`@bot <query>` grid & list results) | `inline_bots/*` | `[~]` | `[x]` | `[x]` | `[~]` | `[x]` | `tgrs-engine` omits thumbnails/GIF types & ignores `silent`; `tgrs-xilem` renders list-only (ignores grid & thumbnails); missing `switch_pm` & prepared inline messages. |
| Bot `/start` button, Bot Commands menu, Reply Keyboards, Inline Keyboards (callback, URL, switch-inline, WebApp, buy, game, login URL, copy text) | `chat_helpers/bot_command.cpp`, `bot_keyboard.cpp`, `history_reply_keyboard.cpp`, `history_view_bot_menu_button.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Opt-in behind `--features bot-keyboards` (`#52`): inline keyboards (callback, URL, copy text, switch-inline), custom reply keyboards, and `/start` CTA (WebApp/buy/game deferred). |
| Bot Attachment Menu & Bot Forum threads | `inline_bots/bot_attach_web_view.cpp`, `window_session_controller_bot_forum.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Mini Apps / Web Apps (embedded WebView, `tgw` runtime, Main Menu bots, tabbed/full-screen apps) | `webview/`, `tgw/*`, `data/data_bot_app.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `—` | Missing end-to-end. |
| Manage owned Bots (edit info, media previews, localization, create managed bot, affiliate `starref`, earnings) | `boxes/peers/edit_bot_info_box.cpp`, `create_managed_bot_box.cpp`, `info/bot/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |

### 14. Payments, Passport, Stars, Gifts, TON Wallet, Premium & Business

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| In-app Payments & Checkout (cards, shipping, tip, Stars checkout, subscriptions) | `payments/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Telegram Passport (encrypted ID documents, scans, share with services) | `passport/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Telegram Stars (balance, top-up, history, paid messages/media, earn, withdraw) | `settings/sections/settings_credits.cpp`, `api/api_credits.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Star Gifts & Unique Collectibles (send, upgrade, collections, resale marketplace, auctions, crafting, on-chain offers/transfers) | `boxes/star_gift_*`, `info/peer_gifts/*`, `data/components/gift_auctions.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Built-in TON Wallet (seed/vault, transfers, staking, onramp, TON Connect, collectibles) | `wallet/*`, `gram/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Telegram Premium (subscribe, gift, double limits, 4 GB uploads, badge, feature unlocks) | `settings/sections/settings_premium.cpp`, `boxes/premium_*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end (server-side limits apply passively to existing Premium accounts). |
| Telegram Business (location, working hours, greeting, away, quick replies `/shortcuts`, chat intro, chat links, connected chatbots) | `settings/business/*`, `data/business/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |

### 15. Data Export, Networking, Proxy & MTProto

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Full Account & Per-Chat Data Export (HTML/JSON, selective chats/media/size/date ranges) | `export/*` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end (note: must stay user-initiated per `COMPLIANCE.md` §4.2). |
| Proxy support (SOCKS5, HTTP, MTProto proxy) | `core/core_settings_proxy.cpp`, `mtproto/` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Configured via `[telegram.proxy]` in `config.toml` (`tgrs-engine` ignores `http_only`). |
| Interactive Proxy Manager UI (multiple proxies, ping, rotation, IPv6, system proxy, `tg://proxy` links) | `boxes/connection_box.cpp`, `core/proxy_rotation_manager.cpp` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end (`config.toml` single static proxy only). |
| Connection status widget (`Connecting...` / `Updating...`) | `window/window_connecting_widget.cpp` | `[~]` | `[~]` | `[~]` | `[~]` | `[~]` | Shown only during initial auth `Connecting`; no persistent reconnect banner in main shell. |
| Telegram Test DC support | `mtproto/` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Configured via `[telegram] use_test_dc = true`. |

### 16. Theming, Appearance, Localization & Accessibility

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Built-in Themes (Day, Night, Tinted, Classic) & Auto-Night mode (OS dark mode sync) | `window/themes/window_themes_embedded.cpp`, `settings_chat.cpp` | `—` | `—` | `[~]` | `[~]` | `[~]` | Only **Night** built-in (`Policy: DECISIONS.md`); custom themes via `theme.toml`. No in-UI theme switcher or OS dark-mode sync. |
| Cloud Themes, `.tdesktop-theme` / `.tdesktop-palette` import/export & interactive Theme Editor | `window/themes/*`, `data/data_cloud_themes.cpp` | `[x]` | `[~]` | `[x]` | `[x]` | `[x]` | Opt-in behind `--features tdesktop-theme` (`#75`, dedicated `tgrs-tdesktop-theme` crate): `.tdesktop-palette`/`.tdesktop-theme` ↔ `theme.toml` import/export + Cloud Themes (`getThemes`, `installTheme`, `createTheme`, `updateTheme`, `saveTheme`) on `grammers`. |
| Chat Wallpapers (gallery, blur/dim/pattern/motion, per-chat wallpapers) | `boxes/background_box.cpp`, `background_preview_box.cpp` | `[ ]` | `[ ]` | `[~]` | `[~]` | `—` | Global `[background]` image/fit/opacity in `theme.toml` (all 4 GUIs); no wallpaper gallery UI or per-chat server wallpapers. |
| Fonts (system family, fallbacks, per-element sizes/weights) | `settings/sections/settings_chat.cpp` (`chat/font`) | `—` | `—` | `[x]` | `[x]` | `—` | Configurable via `[fonts]` in `theme.toml` (zero bundled fonts, `Policy: DECISIONS.md`); no in-UI font picker. |
| Interface scale (100%–300%) & Power Saving mode (granular animation toggles) | `settings/settings_scale_preview.cpp`, `settings_power_saving.cpp` | `—` | `—` | `[ ]` | `[ ]` | `—` | No UI scale slider or Power Saving panel (`[app] low_memory` reduces caches/previews). |
| Localization: Dynamic UI Language switcher, Cloud Langpacks & RTL | `boxes/language_box.cpp`, `lang/*` | `[ ]` | `[ ]` | `[~]` | `[~]` | `[~]` | Fluent (`tgrs-i18n`) with embedded English (`en`) only; no language switcher, cloud langpacks, or RTL layout. |
| Screen Reader / Accessibility | `dialogs_inner_widget_accessibility.cpp`, `history_inner_widget_accessibility.cpp` | `—` | `—` | `[ ]` | `[ ]` | `[ ]` | **`Policy: DECISIONS.md`** — `accessibility` disabled in `rune`; no accessibility tree wired. |
| Unified hot-reloaded `theme.toml` (colors, sizes, controls, panel layout, custom action buttons) | `—` *(tgrs-specific)* | `—` | `—` | `[x]` | `[x]` | `[x]` | Live-reloads on save in all 5 frontends; Waybar-style custom panel order & safe action buttons. |

### 17. Notifications, Presence & System Integration

| Feature | `tdesktop` reference (`Telegram/SourceFiles/...`) | Engine | TDLib | App | 3 GUIs | TUI | Gaps & Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Global scope (Private/Groups/Channels) & per-chat Notification settings | `settings/sections/settings_notifications.cpp` | `[~]` | `[x]` | `[x]` | `[x]` | `[x]` | `tgrs-engine` ignores per-chat overrides & `Mentions`/`PinnedMessages`. Neither supports per-chat custom sounds or "Contact joined Telegram" event toggle. |
| Desktop notifications (native OS, preview, sound, quiet hours, click-to-open) | `window/notifications_manager*.cpp` | `—` | `—` | `[x]` | `[x]` | `[x]` | Linux (`notify-rust` D-Bus) supports sound, preview, quiet hours, click-to-open; **Windows ignores click-to-open**. Missing: custom Telegram corner popups, screen/corner position, max count, avatar icon, inline reply, mark-as-read button, per-account filtering. |
| Unread count in window / terminal title | `settings/sections/settings_advanced.cpp` (`advanced/title_total_unread`) | `—` | `—` | `[x]` | `[x]` | `[x]` | `[notifications] unread_in_title`; missing title toggles for chat name, chat icon, account name. |
| Online/last-seen status & typing/activity indicators | `data/data_send_action.cpp`, `data_lastseen_status.h` | `[x]` | `[x]` | `[x]` | `[x]` | `[x]` | Always reports online & typing (`Terms: COMPLIANCE.md` §1.4). |
| System Tray icon (unread badge, monochrome, Close-to-tray, Start minimized, Autostart) | `platform/*/tray*`, `settings/sections/settings_advanced.cpp` | `—` | `—` | `[ ]` | `[ ]` | `—` | Missing end-to-end (`Policy: DECISIONS.md` notes no desktop-shell/tray currently). |
| Native vs custom window frame & Hardware Acceleration / OpenGL / ANGLE toggles | `settings/sections/settings_advanced.cpp` | `—` | `—` | `[ ]` | `[ ]` | `—` | Delegated to compositor/toolkit defaults; no settings toggles. |
| Auto-updater, Beta channel, Changelog & Crash reports | `core/update_checker.cpp`, `changelogs.cpp`, `crash_reports.cpp` | `—` | `—` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Experimental flags UI (with import/export) & Telegram Support mode | `settings/settings_experimental.cpp`, `support/*` | `—` | `—` | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Platform support (Linux Wayland/X11, Windows, macOS) | `platform/linux`, `platform/win`, `platform/mac` | `[x]` | `[~]` | `[~]` | `[~]` | `[~]` | **Linux**: Wayland data-control compositors only (no X11, no GNOME clipboard); portal `Request.Close` wired on quit. **Windows**: all 4 frontends build on `grammers` (no `tdlib`), with clickable toast notifications. **macOS**: unsupported (`Policy: DECISIONS.md`). |

### 18. Official Keyboard Shortcuts (`core/shortcuts.cpp` vs. `session::shortcuts`)

| Shortcut | `tdesktop` Command (`core/shortcuts.cpp`) | App (`session::shortcuts`) | 3 GUIs | TUI (`keymap.toml`) | Notes |
| --- | --- | --- | --- | --- | --- |
| `Esc` | Dismiss popovers / selection / search | `[x]` | `[x]` | `[x]` | `Dismiss` |
| `Ctrl+C` | Copy selected text / selected messages | `[x]` | `[x]` | `[x]` | `CopySelected` |
| `Ctrl+F` | Search messages in current chat (`search`) | `[x]` | `[x]` | `[x]` | `SearchMessages` |
| `Ctrl+K` | Focus chat filter (tgrs) / Create link (`tdesktop` input) | `[x]` | `[x]` | `[x]` | Bound to `FocusChatFilter` in `tgrs` (conflicts with `tdesktop` create-link). |
| `Alt+Up` / `Alt+Down` / `Ctrl+PgUp` / `Ctrl+PgDn` | Previous / Next chat (`previous_chat`, `next_chat`) | `[x]` | `[x]` | `[x]` | `StepChat(-1 / 1)` |
| `Ctrl+Alt+Home` / `Ctrl+Alt+End` | First / Last chat (`first_chat`, `last_chat`) | `[ ]` | `[ ]` | `[x]` | Missing in GUI `session::shortcuts` (TUI has `gg`/`G`). |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | MRU chat switcher (`HandlePossibleChatSwitch`) | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| `Ctrl+1..8` | Open pinned chat 1..8 (`pinned_chat1..8`) / Folders 1..6 | `[x]` | `[x]` | `[ ]` | `OpenPinnedSlot(0..7)` in GUIs (no folder slot shortcuts). |
| `Ctrl+0` | Open Saved Messages (`self_chat`) | `[x]` | `[x]` | `[x]` | `OpenSavedMessages` |
| `Ctrl+9` | Open Archive (`show_archive`) | `[x]` | `[x]` | `[x]` | `ToggleArchiveFolder` |
| `Ctrl+Shift+Up` / `Ctrl+Shift+Down` | Previous / Next folder (`previous_folder`, `next_folder`) | `[x]` | `[x]` | `[x]` | `StepFolder(-1 / 1)` (`[`/`]` in TUI). |
| `Ctrl+R` | Mark chat read (`read_chat`) / Record voice (`record_voice`) | `[x]` | `[x]` | `[x]` | `MarkOpenChatRead` only (no voice recording). |
| `Ctrl+J` | Open Contacts (`show_contacts`) | `[x]` | `[x]` | `[x]` | Opt-in behind `--features contacts` (`#50`). |
| `Ctrl+L` | Lock Telegram (`lock_telegram`) | `[ ]` | `[ ]` | `[ ]` | Missing (no local passcode). |
| `Ctrl+Q` / `Ctrl+W` / `Ctrl+M` | Quit / Close / Minimize | `[ ]` | `[ ]` | `[x]` | Missing in GUI `session::shortcuts` (TUI has quit). |
| `Ctrl+Shift+T` / `Ctrl+Shift+W` | Reopen closed window / Close other windows | `[ ]` | `[ ]` | `—` | Missing (single-window only). |
| `Ctrl+]` / `Ctrl+\` / `Ctrl+Space` | Chat preview / Chat menu / Highlighted message menu | `[ ]` | `[ ]` | `[~]` | Missing in GUIs (TUI has leader chat/message menus). |
| `Ctrl+S` | Stash message (`stash_message`) | `[ ]` | `[ ]` | `[ ]` | Missing. |
| `Up` (empty composer) | Edit last outgoing message | `[x]` | `[x]` | `[x]` | All GUIs and TUI. |
| `Ctrl+B` / `Ctrl+I` / `Ctrl+Shift+X` / `Ctrl+Shift+M` / `Ctrl+Shift+P` | Bold / Italic / Strike / Mono / Spoiler | `[x]` | `[~]` | `[ ]` | Selection-aware in `rune`/`gpui`; whole-text in `xilem`; absent in TUI. |
| `Ctrl+U` / `Ctrl+Shift+N` / `Ctrl+Shift+>` | Underline / Clear formatting / Blockquote | `[ ]` | `[ ]` | `[ ]` | Missing end-to-end. |
| Media keys (`Play`/`Pause`/`Stop`/`Prev`/`Next`) | In-app media player controls | `[ ]` | `[ ]` | `—` | Missing (`Policy: DECISIONS.md` — no in-app player). |
| Custom Keyboard Shortcuts editor & `shortcuts-custom.json` + Keys Legend | `settings/sections/settings_shortcuts.cpp`, `boxes/keys_legend.cpp` | `[~]` | `[~]` | `[x]` | GUIs have read-only `CommandGuide` (no custom shortcut editing); TUI supports full custom `keymap.toml`. |

---

## Part III — Per-Frontend Parity Deltas & `tgrs`-Unique Features

### Per-Frontend Gaps Inside `tgrs`

- **`tgrs-rune`** *(1st-class GUI baseline)*:
  - Full multi-step sign-in (with 2FA eye toggle), persistent connection-state banner, in-UI Settings Log Out (2-step confirmation), photo + initials avatars in chat list/strip/profile, cursor-anchored context menus + reaction strip + icons, anchored Emoji/Stickers/GIFs popover, grid + list inline bot panel, window-wide file drop, selection-aware formatting shortcuts, 3rd-column Profile + centered modals + toasts.
  - Shared GUI gaps: no interactive panel splitters, initials-only group avatars in timeline, inline text links/mentions not directly clickable inside bubbles, no per-code-block copy button.
- **`tgrs-gpui`** *(2nd-class GUI)*:
  - Matches `tgrs-rune` (plus floating quick-reaction pill above message menu), including window-wide file drag-and-drop, inline `[fonts.code]` span sizing, persistent connection-state banner, and in-UI Settings Log Out.
- **`tgrs-xilem`** *(3rd-class GUI — deferred from M2)*:
  - 2FA password field is **not masked** and has no show/hide toggle (`screens/auth/mod.rs`).
  - **No cursor popovers**: context menus and Emoji/Stickers/GIFs picker open inside `Panel::Info` instead of anchored popovers.
  - **Initials-only avatars everywhere** (chat rows, `topics_avatar_strip`, profile header never render photo avatars).
  - Formatting shortcuts (`Ctrl+B/I/...`) apply to the **entire composer** (`format_all`) instead of text selection.
  - Inline bot panel is **list-only** (ignores `grid` mode & thumbnails).
  - Photo previews in timeline are **not clickable** (only non-photo `media_bar` has Open).
  - Drag-and-drop works on **X11 only** in `winit`; corner `↓` button ignores `Ctrl+Click` force-bottom.
  - CLI command name still declares `"tgrs-gui"` (`crates/tgrs-xilem/src/cli/mod.rs`).
- **`tgrs-ratatui`** *(2nd-class terminal-native UX)*:
  - CLI stdin auth before TUI starts (no Welcome/country picker/back/resend UI).
  - Hidden/toggleable block-glyph spoilers (`S`), `Forwarded from <origin>` headers, compact link-preview lines, interactive sponsored card (`O` CTA / `I` disclosure), `Up` in empty prompt to edit last own message, and `[chat] group_window_secs` from `theme.toml`.
  - Remaining TUI deltas: no Markdown formatting shortcuts, no `Menu::Send` (uses `ToggleSilent`).

### Capabilities Unique to `tgrs` (Beyond `tdesktop`)

- **Four native frontends sharing one headless session** (`tgrs-rune`, `tgrs-gpui`, `tgrs-xilem`, and terminal `tgrs-ratatui` with `$EDITOR` & custom multi-key `keymap.toml`).
- **Pure-Rust `#![forbid(unsafe_code)]` MTProto backend option** (`tgrs-engine` + `grammers`) alongside optional `tgrs-tdlib`, with deterministic offline `FakeTransport` & JSONL replay testing.
- **Unified hot-reloading `theme.toml`** across all 4 frontends with Waybar-style custom panel sides/order/visibility and safe custom action buttons.
- **Automatic JPEG XL (`.jxl`) to JPEG conversion** on photo upload (preserving ICC profiles).
- **Offline `--demo` fixture mode** across all 4 frontends for zero-account UI testing.

---

## Part IV — Phased Seed for 1:1 Parity Planning

Ordered by dependency and user impact so `docs/PLAN.md` milestones can build cleanly on top of each other:

1. **Phase 0 — `tgrs-engine` (`grammers`) Parity & Bug Closure** *(bring default backend to 100% parity with existing `tgrs-tdlib` + `tgrs-app`)*:
   - *(Done in M1)* Fixed critical stubs/bugs & DB encryption: full `engine.db` AEAD encryption at rest, `privacy_settings` / `set_privacy_rules`, `report_chat`, `email_login`, `next_unread_mention` (`messages.getUnreadMentions`), `forward_messages` return semantics, basic-group leave (`messages.deleteChatUser`), and `tgrs-tdlib` `secret_chats: false`.
   - Remaining: `send_message`/`send_files`/`send_inline_query_result` `silent` flag, text entity parsing (receive) & Markdown entity serialization (send/edit/caption), multi-file albums (`messages.sendMultiMedia`) with real filenames/MIME & `SendAs` split, real `get_sticker_set`/`send_sticker`, real `available_reactions` + per-emoji unreact + custom/paid reactions, `load_chats` pagination + `SupergroupRecord.is_forum` + `BasicGroupFullRecord.members` + `birthdate`/`bot_description`, `notification_settings` per-chat overrides & mentions/pins, inline bot thumbnails/GIF kinds, full live update coverage (drafts, pins, folders, topics, chat meta, blocks, unread mentions), and CDN SHA-256 download support.
2. **Phase 1 — Frontend Parity Polish & Core Messaging Completeness**:
   - *(Done in M2)* Closed `tgrs-gpui` (window drop, inline code size) and `tgrs-ratatui` (hidden spoilers, forward headers, link previews, `group_window_secs`, interactive sponsored card, `Up`-to-edit) deltas, purged `tgrs-egui`, added connection-state banner and Settings Log Out, and wired Windows clickable toast callbacks. Remaining deferred delta: `tgrs-xilem` (`#34`).
   - Add inline clickable links/mentions/hashtags, per-code-block syntax highlighting + Copy, expandable blockquotes, sender photo avatars in timeline, grouped media album collage grid, native `InputTextQuote` quoting, forward caption toggle + destination topic picker, replace sent media, timed mutes, search by sender & date calendar, interactive GUI panel splitters, and full Unicode Emoji / Saved GIFs / Sticker Pack management.
3. **Phase 2 — Server Folders, Groups/Channels/Forums Admin, Polls, Scheduling & Contacts**:
   - Server-synced Custom Chat Folders CRUD + shareable links + Saved Messages sublists & tags.
   - Group/Channel creation & settings editor, full paginated member roster + permissions/bans/admin log, invite links & join requests, Forum Topics CRUD, Channel post view counts & Comments/Discussions, Common Groups & Similar Channels.
   - Polls/Quizzes & Checklists (view/vote/create), Scheduled messages + Message Stash + Send As, Contacts CRUD & Contact cards, Locations/Venues, Message Translation & Fact-checks.
4. **Phase 3 — Account Security, Multi-Account & Desktop Power Features**:
   - Multi-account switcher, Local Passcode + Auto-Lock, 2FA Cloud Password management, Passkeys, Connected Websites, Global Auto-Delete & Account Self-Destruct TTL, Profile photo/video/birthday/color/emoji-status editing.
   - Interactive Settings UI for Proxies (ping/rotation), Auto-download matrix, Custom Keyboard Shortcuts editor, UI Scale, Language switcher (cloud langpacks + RTL), Multi-window support, System Tray & Close-to-tray, `tg://` deep link router, and Data Export.
5. **Phase 4 — Rich Media, Calls, Stories, Bots/Mini Apps & Commerce** *(requires revisiting `DECISIONS.md` where noted)*:
   - Bot Commands menu, Reply & Inline Keyboards, Bot Attachment Menu.
   - *(Revisit `DECISIONS.md`)* In-app Media Lightbox, Streaming Audio & Video Player, Photo & Video Editor, Voice/Video message recording & transcription.
   - Stories (viewer & composer), 1:1 & Group Calls / Live Streams (WebRTC/`tgcalls` + `tde2e`), Mini Apps (WebView), Payments / Stars / Gifts / TON Wallet / Passport / Premium / Business.
