# Plan: tgrs Architecture Rework & 3-Way UI Overhaul

## Goal

Rework `tgrs` into a clean 9-crate layered workspace under `crates/` (`tgrs-core`,
`tgrs-tdlib`, `tgrs-app`, three toolkit design systems `tgrs-ratatui-ui`,
`tgrs-xilem-ui`, `tgrs-gpui-ui`, and three binaries `tgrs-ratatui`, `tgrs-xilem`,
`tgrs-gpui`), break all monolithic UI blobs into atomic per-component directory modules
and modular `screens/` + `widgets/`, and bring all three frontends to Telegram
Desktop-inspired UX and feature parity (within terminal limits for Ratatui). Done when
all milestones pass `scripts/gates.sh` and `scripts/stress.sh 20`.

## Decisions

Asked (the user, 2026-12-17, QA selector):
- Crates move under `crates/<name>/` with `crates/README.md` (superseding `docs/CRATES.md`).
- 9 crates with one shared `tgrs-app`; `tgrs-tdlib` is strictly a conversion and client
  adapter layer around `tdlib-rs`, not a replacement for it.
- Binary names match crate names: `tgrs-ratatui`, `tgrs-xilem`, `tgrs-gpui`.
- Granular, cherry-pickable commits; run full `scripts/gates.sh` at major milestones.

## Architecture

| Crate | Layer | Owns |
| ----- | ----- | ---- |
| `tgrs-core` | Domain | Pure domain model (`model/`), in-memory `store/`, rules, ports; no `tdlib-rs`, no `serde_json`, no IO |
| `tgrs-tdlib` | Backend adapter | Conversion layer (`convert/`) and TDLib client (`client/`) wrapping `tdlib-rs` |
| `tgrs-app` | Application & services | Shared config, settings, logger, XDG paths, keychain, portals, notifications, JXL photo conversion, attachments, shared GUI/session bridge & demo fixture |
| `tgrs-ratatui-ui` | Design system (Ratatui) | Terminal `tokens/`, `atoms/<name>/`, `molecules/<name>/`, image previews, file explorer; zero workspace deps |
| `tgrs-xilem-ui` | Design system (Xilem) | Xilem/Masonry `tokens/<name>/`, `atoms/<name>/`, `molecules/<name>/`, `icons/`; zero workspace deps |
| `tgrs-gpui-ui` | Design system (GPUI) | GPUI `tokens/<name>/`, `atoms/<name>/`, `molecules/<name>/`, `icons/`; zero workspace deps |
| `tgrs-ratatui` | Frontend (TUI) | Ratatui binary: CLI, keymap, TUI theme adapter, `$EDITOR`, app loop, `screens/`, `widgets/` |
| `tgrs-xilem` | Frontend (Xilem) | Xilem binary: CLI, state, `screens/`, `widgets/`, event wiring |
| `tgrs-gpui` | Frontend (GPUI) | GPUI binary: CLI, state, `screens/`, `widgets/`, event wiring |

## Milestones and steps

### M1. Workspace layout, crate renames, and `libtgrs` split

- [x] 1.1 Move existing 7 crates under `crates/`, rename `tgrs` -> `tgrs-ratatui`,
      `tgrs-tui-ui` -> `tgrs-ratatui-ui`, `tgrs-gui-ui` -> `tgrs-xilem-ui`,
      `tgrs-gui` -> `tgrs-xilem`, and move `docs/CRATES.md` -> `crates/README.md` (`251feae`).
- [x] 1.2 Split `libtgrs` into `tgrs-core` (pure domain model & store, zero `tdlib-rs`)
      and `tgrs-tdlib` (`tdlib-rs` conversion & client adapter layer); remove `libtgrs` (`49dfc38`).
- [x] 1.3 Run `scripts/gates.sh` across all levels and update docs/CI paths.

### M2. Shared session layer & modular design systems / frontends

- [x] 2.1 Deduplicate shared GUI bridge/session commands, events, snapshots, and demo
      fixture into `tgrs-app` (`bridge/` and `demo/`), removing duplicates from
      `tgrs-xilem` and `tgrs-gpui` (`231c67c`, `488963f`).
- [x] 2.2 Modularize `tgrs-xilem-ui` into per-component directory modules (`tokens/<x>/`,
      `atoms/<x>/`, `molecules/<x>/`, `icons/`, `bubble/`, `classes/`) with sibling
      `tests.rs` (`7f99490`).
- [x] 2.3 Modularize `tgrs-xilem` into `cli/`, `state/`, `screens/<name>/`
      (breaking up `views/mod.rs` and `views/overlays.rs`) (`d9fe7c8`).
- [x] 2.4 Create `tgrs-gpui-ui` design system crate (`tokens/<x>/`, `atoms/<x>/`,
      `molecules/<x>/`, `icons/`) with sibling `tests.rs` and zero workspace deps (`232ec83`).
- [x] 2.5 Modularize `tgrs-gpui` into directory modules (`cli/`, `state/`, `app/`,
      `screens/<name>/`) breaking up the 4,122-line `app.rs` monolith (`fdf56e7`).
- [x] 2.6 Audit `tgrs-ratatui-ui` atoms/molecules (already per-component folder modules with sibling `tests.rs`).

### M3. Telegram Desktop UX overhaul & 3-way feature parity

- [x] 3.1 Wire Shared Media browser and online presence indicators into `tgrs-xilem-ui`
      and `tgrs-xilem` (`7edd5c7`).
- [x] 3.2 Wire online presence dots (`avatar_circle`), Report overlay, and Shortcuts &
      Guide drawer into `tgrs-gpui` (`024d26e`).
- [x] 3.3 Update docs (`AGENTS.md`, `docs/ARCHITECTURE.md`, `CHANGELOG.md`, CI workflows).
- [x] 3.4 Add `tdesktop` interaction parity across `tgrs-app`, `tgrs-gpui-ui`, `tgrs-gpui`, `tgrs-xilem-ui`, and `tgrs-xilem`:
      inline selectable & copyable message text (`SelectableText` in GPUI, unblocked `prose` in Xilem),
      multi-select copy/forward/delete bar, searchable ForwardPicker with "hide sender name" (`send_copy`),
      clickable reply/search/pinned jump-to-message with highlight, clickable reaction pills,
      6 `ChatFolderFilter` tabs (`All`, `Unread`, `Personal`, `Groups`, `Channels`, `Archive`),
      GPUI keyboard shortcuts (`Ctrl+C`, `Ctrl+F`, `Ctrl+K`, `Esc`), double-click quick reply,
      Chat Info quick actions, Edit Profile drawer, and floating scroll-to-bottom button (`9b43978`, `28d87dd`, `2bf3311`, `5d13c28`, `8e26d05`).
- [x] 3.5 Fix Telegram session identity (`device_model`, `system_version`, document `api_id` / `tdlibexample`), implement RAM optimizations (`low_memory`, bounded caches, chat-switch eviction, 1 Tokio worker, explicit `gui.font_family` wiring), and audit local `tdesktop` repo into `docs/TDESKTOP_UI_SPEC.md` + `design/tokens.json` (`f8e8ac8`, `3d67653`, `15e9eef`).
- [x] 3.6 Final verification: `scripts/gates.sh` across all 9 crates.

### M4. Shared view-models in `tgrs-app` (the user, 2026-12-22)

Every frontend only maps input to actions and draws; what a screen holds and does lives
once in `tgrs-app::session`: the state, an `Action` enum, `update(action) -> Effects`
(commands for the backend, scroll and input changes for the view) and plain-data view
models. Decided with the user (QA selector, 2026-12-22): shared view-models, all
frontends, union of capabilities.

- [x] 4.1 `tgrs-app::session`: auth, sidebar (folders, filter, forum topics), timeline
      rows (day pills, unread divider, grouping), jumps and reply-returns, selection and
      copy, composer (reply/edit, silent, drafts, `@bot` inline queries, sticker picker),
      overlays (the union of the GPUI and Xilem drawers), media requests and status,
      backend events reduced into the state; tests without a toolkit.
- [x] 4.2 `tgrs-gpui` on the session: `TelegramApp` keeps only GPUI handles (focus,
      inputs, list state, images, context-menu position) and dispatches actions.
- [x] 4.3 `tgrs-xilem` on the session: its copies of the commands, events and overlays go;
      the adapter keeps only image decoding.
- [x] 4.4 `tgrs-ratatui` use cases into `tgrs-app`: keychain and media helpers it copies,
      and the requests its action loop makes, go through the shared bridge.
- [x] 4.5 `tgrs-ratatui` screens on the session's state and view models where a GUI screen
      shows the same thing.

### M5. Shared assets

- [x] 5.1 `assets/` at the repository root, embedded at build time: `icons/*.svg` (from
      the SVGs hard-coded in the GUI design systems) and `tokens/*.json` (W3C design
      tokens, moved from `design/`). The GUI design systems map the tokens to their
      toolkit; the TUI keeps `theme.toml` and takes its glyphs from `icons/glyphs.json`.
      The strings are in `locales/en/*.ftl` (M6).

### M6. Fluent i18n

- [x] 6.1 Loader in `tgrs-core` (English); every user-facing string of every frontend
      and of the session's view models comes from `assets/locales/en`.

### M7. `gpui-component`

- [x] 7.1 `tgrs-gpui-ui` builds on `gpui-component` 1.1 (input, button, list, popover,
      tabs, scrollbar) themed from the shared tokens; the hand-rolled atoms go.

### M8. egui frontend

- [x] 8.1 `tgrs-egui-ui` (design system) and `tgrs-egui` (frontend, `eframe`) on the
      session, with every capability of the other frontends.

### M9. Rune frontend

- [x] 9.1 `tgrs-rune-ui` and `tgrs-rune` on [anomalyco/rune](https://github.com/anomalyco/rune)
      (git, pinned rev) on the session; widgets Rune lacks are built in `tgrs-rune-ui`.

### M10. Telegram API compliance, `tgrs-client` facade & `tgrs-engine` (`feat/grammers-migration`)

- [x] 10.1 Telegram API terms compliance across both backends: remove `appear_online` &
      `send_typing` toggles (`b5e8672`), add unofficial client notice & `recover@telegram.org`
      across README & all five frontends (`4f464b2`), add default-on `sponsored-messages`
      feature across backends/app/frontends (`977379e`), record every Terms & MTProto rule
      in `docs/COMPLIANCE.md` (`3d0fa27`).
- [x] 10.2 Backend-neutral `tgrs-core` client/chat/user/topic/error/`Store` types (`77a7402`),
      TDLib record conversions (`9828091`), and `tgrs-client` facade removing all `tdlib-rs`
      leakage outside `tgrs-tdlib` (`2140091`).
- [x] 10.3 New `tgrs-engine` crate: keychain-encrypted auth keys (`ChaCha20-Poly1305` +
      `Zeroizing`), dedicated `engine.db` on `rusqlite` (default, system `libsqlite3`) +
      optional `turso`, flood-wait `RequestScheduler`, chunked `FileManager` with
      `FILE_REFERENCE_EXPIRED` refresh, `UpdateApplier`, `MtprotoTransport` trait +
      `FakeTransport`, and `EngineClient` wired behind optional `grammers` & `turso`
      features (`2f8d895`, `ba33472`, `d9cd773`).
- [x] 10.4 Sanitized update replay verification (`tgrs-engine::replay`) comparing live &
      cold-restart state against TDLib store semantics across Memory, SQLite, and Turso,
      including multi-hour offline gap recovery (`e0d8649`).
- [x] 10.5 Security, performance, and compliance audit of `tgrs` recorded in `docs/AUDIT.md`
      (`6009d16`, `08c34f6`, `263cfe5`, `a409b50`, `912d706`).
- [ ] 10.6 Clone and refactor independent `grammers` fork (`../grammers`, `crypto-bigint` +
      `zeroize`, proxies, CDN error handling) and wire live `MtprotoTransport` (pending
      network access + maintainer review).

### M11. `tgrs-linux`: Linux' side in a crate of its own (`refactor/tgrs-linux`)

`tgrs-app` becomes a wrapper over one crate per system: `tgrs-linux` and `tgrs-windows` offer
the same functions, and one `cfg` in `tgrs-app` picks the crate. Nothing changes for the user.
Decided with the user (QA selector, 2026-12-27): the name, everything of Linux moves but the
keychain (`keyring` covers both systems), the branch starts at the Windows port (PR #19), and
the Windows build is checked by its author.

| Module, in both crates | What |
| ---------------------- | ---- |
| `clipboard` | `offered`, `contents`, `text`, `set_text` |
| `dialog` (feature `file-chooser`) | `pick_files`: the paths, none if it was closed, or an `io::Error` |
| `files` | `open_url`, `open_file`, `is_executable_type`, `allowed_name`, `uri_path` |
| `dirs` | `BaseDirs::from_lookup`, `cache_home` |
| `notifications` (feature `notifications`) | `show` |

- [x] 11.1 Drop the portal helpers of `file_chooser` that only their tests use (`c100ddd`).
- [x] 11.2 `tgrs-linux` with `clipboard`; `tgrs-app` picks the platform crate in `lib.rs` (`59899b6`).
- [x] 11.3 `dialog`: the portal's file dialog (`64f3e0b`).
- [x] 11.4 `files`: opening files and links, the types of programs, names and URIs (`a4d6e19`).
- [x] 11.5 `dirs`: the XDG directories, and the cache's (`116611e`, `519fecd`).
- [x] 11.6 `notifications`: markup, and the click that opens the chat (`f8d051b`).
- [x] 11.7 Full gates, stress, the program in a scratch home; a type check for Windows.

### M12. `grammers` by default, and Windows in CI (`refactor/tgrs-linux`)

Decided with the user (QA selector, 2026-12-27): `grammers` replaces TDLib as the default
backend and Cargo feature, and TDLib is a backup that has to be built in; whoever used TDLib
signs in again. CI runs clippy, the tests and the release build on Windows too, with the default
features, and a release has a `.zip` with each program for Windows.

- [x] 12.1 `grammers` in the default features and the configuration; `tgrs-tdlib` out of
  `default-members`; docs, and the API terms read again (`08fa485`).
- [x] 12.2 `clippy (windows)`, `test (windows)` and `windows` (release build) in CI (`f8ffe09`).
- [x] 12.3 `deploy.yml` builds without TDLib, and for Windows (`e188f82`).
- [ ] 12.4 The Windows jobs pass on GitHub (they can't be run here).

### M13. Content that disappears, and live updates, in `tgrs-engine` (`refactor/tgrs-linux`)

`tgrs-engine` kept what Telegram's terms (§1.4) say must disappear: self-destructing media, and
messages that were deleted or whose auto-delete timer ran out. The user decided on 2026-12-28 to
connect Telegram's updates, which the engine never received, and not to show self-destructing
media at all.

- [x] 13.1 Self-destructing media is a text that sends the user to their phone; it's never a file.
- [x] 13.2 A deleted message goes from the chat, its pins, the chat list, the database and the
  file cache; also when Telegram names only the message, not the chat.
- [x] 13.3 A message with an auto-delete timer goes when it runs out, without a connection too.
- [x] 13.4 What the history no longer has goes from the database, and so does what older versions kept.
- [x] 13.5 Updates arrive while tgrs runs, and those missed since the last run (`MtprotoTransport::next_updates`).
- [ ] 13.6 Checked with a real account.

### M14. A theme that can change everything: the shared part (`feat/theming`)

`theme.toml` reached only the TUI, and only its colours, borders and selection marker. Decided
with the user (QA selector, 2026-12-28): one `theme.toml` for all five frontends; it is applied
when it is saved; panels have a side, a size, an order and can be hidden, and their buttons are
ordered lists, as in Waybar, ashell and abar; the user's own buttons run actions of tgrs, never
programs; the look's keys leave `config.toml` without a fallback (breaking); the built-in theme
is Night only. egui comes first and proves the format.

The file; every key is optional, and what is left out is Night's:

```toml
[palette]                       # names for colours, used below
blue = "#89b4fa"

[colors]                        # the design tokens' names (assets/tokens)
"surface.window" = "#1e1e2e"
"accent.primary" = "blue"

[sizes]                         # likewise, in logical pixels
"message.maxWidth" = 520
"radius.control" = 4

[fonts]
family = "Inter"
fallback = ["sans-serif", "monospace", "emoji"]
size = 14
[fonts.message]                 # per element: family, size, bold
size = 15                       # message, sender, time, chat_name, chat_preview,
[fonts.code]                    # panel_title, panel_subtitle, folder, button, input,
family = "JetBrains Mono"       # badge, code

[background]                    # behind the messages
image = "~/Pictures/wall.png"   # or relative to theme.toml
fit = "cover"                   # cover, contain, stretch, tile, center
opacity = 0.4

[controls.button]               # button, icon_button, chip, tab, input, bubble_in,
radius = 4                      # bubble_out, badge, chat_row, menu
padding = [12, 6]
background = "surface.elevated"
foreground = "text.primary"
hover = "surface.hover"
border = "accent.primary"
border_width = 1

[chat]
avatars = true
compact = false
media_max_width = 340

[panels.folders]                # folders, chats, header, pinned, composer, info, status
visible = true
side = "left"                   # left or right; header, pinned, composer, status: top or bottom
size = 68
order = 0                       # among the panels of a side, the lowest at the window's edge

[panels.header]
right = ["topics", "search", "pins", "info", "menu"]   # what isn't listed isn't shown
[panels.composer]
left = ["attach", "paste"]
right = ["picker", "silent", "archive", "send"]

[buttons.archive]               # a button of the user's own, or another look for tgrs's
icon = "folder_archive"         # an icon of assets/icons, or
text = "Archive"
action = "toggle_archive"
```

`[ui.*]` and `[highlight.*]` stay the TUI's. An entry that is wrong is skipped with a warning
that names it, as before; a file that isn't TOML keeps the last good theme and says so in the
status line. Sponsored messages can't be hidden (COMPLIANCE.md).

- [x] 14.1 `tgrs_app::theme`: `[palette]`, `[colors]` and `[sizes]` over the built-in tokens.
- [x] 14.2 `[fonts]`: the family, the size and the weight of each element.
- [x] 14.3 `[controls]`: each control's look.
- [x] 14.4 `[background]` and `[chat]`.
- [x] 14.5 `[panels]` and `[buttons]`; actions of the session by name.
- [x] 14.6 `theme::Watch`: tells a frontend when the file changed.

### M15. egui follows the theme

- [x] 15.1 The design system's tokens can be replaced while it runs.
- [x] 15.2 Every frontend: `--theme`, colours, the font and the sizes from the theme; the look's
  keys leave `config.toml`.
- [x] 15.3 egui applies the theme when it is saved.
- [x] 15.4 The font of each element.
- [x] 15.5 Controls.
- [x] 15.6 The background.
- [x] 15.7 Panels: side, size, order, hidden or not.
- [x] 15.8 The buttons on them.
- [x] 15.9 Every token does something in egui; those of the panels' sizes and three others that
  no frontend read are gone. A test keeps it so.

### M16. GPUI follows the theme

- [x] 16.1 Applied when it is saved.
- [x] 16.2 The font of each element.
- [x] 16.3 Controls.
- [x] 16.4 The background.
- [x] 16.5 Panels.
- [x] 16.6 The buttons on them.
- [x] 16.7 Every token does something.

### M17. Xilem follows the theme

- [x] 17.1 Applied when it is saved.
- [x] 17.2 The font of each element.
- [x] 17.3 Controls.
- [x] 17.4 The background.
- [x] 17.5 Panels.
- [x] 17.6 The buttons on them.
- [x] 17.7 Every token does something.

### M18. Rune follows the theme

- [x] 18.1 Applied when it is saved.
- [x] 18.2 The font of each element.
- [x] 18.3 Controls.
- [x] 18.4 The background.
- [x] 18.5 Panels.
- [x] 18.6 The buttons on them.
- [x] 18.7 Every token does something.

### M19. The TUI

- [x] 19.1 Panels: sides, sizes, order and visibility; `[tui]` loses its two `show_` keys.
- [x] 19.2 The title bar's and status bar's content as lists.
- [x] 19.3 Applied when it is saved.
- [x] 19.4 `[palette]` names in `[highlight]`.

### M20. Backported fixes, countries, and sign-in backend detours (`feat/selpats-backport`)

Selected backports and reworks from `selpats/tgrs` (the user, 2026-12-28, QA selector): zero new
binary assets, zero new file formats, single `AGPL-3.0-or-later` license, full `theme.toml`
customizability, and parity across all four GUI frontends (`tgrs-rune`, `tgrs-egui`, `tgrs-gpui`,
`tgrs-xilem`).

- [x] 20.1 Windows system time zones (`jiff` `tzdb-bundle-platform`) and Rune debug-assertions
      workaround (`rune-runtime-paint`).
- [x] 20.2 Country dialing codes and phone-number formatting in `tgrs-core::countries`.
- [x] 20.3 Sign-in backend detours (go back, switch QR/phone while waiting, resend code via SMS)
      and `grammers` 5-minute QR timeout fix across `tgrs-core`, `tgrs-client`, `tgrs-engine`,
      `tgrs-tdlib`, and `tgrs-app`.
- [x] 20.4 Richer shared view-model metadata in `tgrs-app::session::view_model` (per-message
      time/day, grouping start/end with configurable window, reply sender/preview, edited message
      preview, current user identity).

### M21. Purge `signs.ttf` binary font with SVG icons

- [x] 21.1 Add plain-text `assets/icons/check_double.svg` and `assets/icons/star.svg`, remove
      `assets/fonts/signs.ttf`, `assets/fonts/signs.py`, and `tgrs_assets::fonts::SIGNS`, and
      render read receipts and custom-emoji reaction badges via SVG icons in all four GUI
      frontends (`tgrs-ratatui` keeps terminal glyphs).

### M22. Shared multi-step sign-in across all four GUI frontends

- [x] 22.1 Reworked multi-step sign-in state machine and view models in `tgrs-app::session::auth`
      (welcome page, QR code, phone number with searchable country picker and formatting, code
      input with SMS resend, 2FA password keeping the show-password toggle, registration, and back
      navigation at every step), tested without a toolkit.
- [x] 22.2 Wire multi-step sign-in into `tgrs-rune`, `tgrs-egui`, `tgrs-gpui`, and `tgrs-xilem`
      styled with `theme.toml`.

### M23. `theme.toml` UX knobs, categorized Settings, menu icons, and Send menu (`tgrs-app`)

- [x] 23.1 Extend `theme.toml` with reversible defaults for the reworked UX: `[chat]`
      (`bubble_tails`, `group_window_secs`), `[panels.status]` (`style = "toast" | "bar"`),
      `[panels.info]` (`mode = "modal" | "panel"`), and `[panels.chats]` (`topics_avatar_strip`).
- [x] 23.2 Shared categorized Settings pages (Privacy & Security, Chat Settings, Advanced,
      Shortcuts), `MenuItem::icon`, and `Menu::Send` ("Send without sound") in `tgrs-app::session`,
      keeping `tgrs-ratatui` popups compatible.

### M24. Reworked UX across all four GUI frontends

- [x] 24.1 `tgrs-rune-ui` and `tgrs-rune`: grouped bubble corners & tails, inline meta, toasts +
      right-click Send menu, menu icons, avatar-only chat strip beside forum topics, 3rd-column
      profile / centered modal overlay layer, and categorized Settings.
- [x] 24.2 `tgrs-egui-ui` and `tgrs-egui`: matching UX rework and tests.
- [x] 24.3 `tgrs-gpui-ui` and `tgrs-gpui`: matching UX rework and tests.
- [x] 24.4 `tgrs-xilem-ui` and `tgrs-xilem`: matching UX rework and tests.
- [x] 24.5 Docs, changelog commit, stress tests (`scripts/stress.sh 20`), release `--demo`
      verification, and full `scripts/gates.sh`.

### M25. Critical Improvements & Security (GitHub Milestone `M1`, `fix/m1-critical-security`)

Closes the critical security, privacy, and silent-stub gaps in `tgrs-engine` and `tgrs-tdlib`
(`#25`, `#26`, `#27`, `#28`) and adds an opt-in live Telegram Test-DC compliance harness (`#29`).

- [x] 25.1 Fix misleading `secret_chats: true` capability flag in `tgrs-tdlib` and align docs (`cdb2b60`, `#27`).
- [x] 25.2 Implement real `account.getPrivacy` and `account.setPrivacy` RPCs across all 9 `PrivacySetting`s with peer-hash caching in `tgrs-engine` (`a356658`, `#26`).
- [x] 25.3 Fix five silent stubs and semantic mismatches in `tgrs-engine`: `report_chat`, MTProto Layer 237 `email_login` verification, `next_unread_mention` (`messages.getUnreadMentions` + `readMentions`), `forward_messages` failed-count contract, and basic-group `leave_chat` (`messages.deleteChatUser`) (`767e17b`, `#28`).
- [x] 25.4 Encrypt `engine.db` cached tables (`chats`, `users`, `topics`, `messages`, `send_queue`) at rest with per-row AAD `ChaCha20-Poly1305` across `rusqlite` and `turso`, with in-memory offline search, key rotation + vacuum, and automatic v2 -> v3 migration (`f84e6a4`, `#25`).
- [x] 25.5 Add `#[ignore]` live Telegram Test-DC integration harness (`crates/tgrs-engine/tests/live_test_dc.rs`) enforcing `use_test_dc = true` and synthetic `+99966XXXXX` numbers (`b15833c`, `#29`).
- [ ] 25.6 Maintainer manual step (`#29`): register dedicated `api_id`/`api_hash` at `my.telegram.org`. (Note: Telegram discontinued Test DC; live validation uses regular DCs once registered.)

### M26. Milestone 2 — Polish Existing Features (`#30`–`#33`, `#35`)

- [x] 26.1 Purge `tgrs-egui` and `tgrs-egui-ui` from the workspace, Cargo manifests/lockfile, CI, and docs (`0345dd6`, `#33`).
- [x] 26.2 Fix `login_stops_when_input_ends` TDLib exit race by closing TDLib cleanly on stdin EOF/Ctrl+C instead of calling `std::process::exit`, and replace `ashpd`'s blocking file-chooser `send()` with direct `ashpd::zbus` `OpenFile` + `Request.Response` + `Request.Close` cancellation (`368c25a`, `7d28436`, `#35`).
- [x] 26.3 Polish `tgrs-rune` (1st-class) and `tgrs-gpui` (2nd-class): window-wide drag-and-drop and inline `[fonts.code]` sizing in `tgrs-gpui`, persistent connection-state banner across TDLib/`tgrs-engine` and GUIs, and in-UI Log Out action in Settings with 2-step confirmation (`dac71be`, `0a72d15`, `9397d61`, `#30`).
- [x] 26.4 Polish `tgrs-ratatui` (2nd-class TUI): hidden/toggleable block-glyph spoilers (`S`), `Forwarded from <origin>` headers, compact link-preview lines, `[chat] group_window_secs` from `theme.toml`, interactive sponsored card actions (`O` CTA / `I` disclosure), and `Up` in empty prompt to edit last own message (`f02b4b9`, `0bb253f`, `#31`).
- [x] 26.5 Polish Windows (2nd-class platform): wire clickable toast notification callbacks in `tgrs-windows` via `notify-rust`'s `wait_for_response` with bounded concurrent click waiters (`a9837ff`, `#32`).
- [ ] 26.6 Deferred to a later pass (`#34`): `tgrs-xilem` (3rd-class) regressions.

### M27. Milestone 3 — `grammers` & `tgrs-engine` TDLib Parity (`#36`–`#42`)

Brings `tgrs-engine` (`grammers`) to 1:1 parity with `tgrs-tdlib` on all already-exposed `tgrs-app`
workflows, adopting `Gigas002/grammers` M2+M3 opt-in features (`ca2563f`) while keeping CDN
downloads opt-in behind an off-by-default `cdn` Cargo feature.

- [x] 27.1 Pin `grammers-*` to M3 (`ca2563f`), delegate `tgrs-engine::scheduler::RequestScheduler` to `grammers_client::scheduler::RequestScheduler` (3-lane priority concurrency gating), and wire off-by-default `cdn` feature across `tgrs-engine` -> `tgrs-client` -> `tgrs-app` -> frontends (`55bc524`, `#36`).
- [x] 27.2 Decode incoming Layer 237 `MessageEntity` spans (UTF-16 emoji-safe, matching `tgrs-tdlib`'s `TextStyle` rules) and parse outgoing Telegram-flavor Markdown for sends, edits, and captions (`b32ac12`, `#37`).
- [x] 27.3 Send multi-file albums via `messages.sendMultiMedia` (partitioned with `send_groups`), populate `DocumentAttributeFilename` and real MIME types, and honor `to.silent` across text, media, and inline bot sends (`a7d2886`, `#38`).
- [x] 27.4 Add per-list dialog pagination (>100 chats), upfront `BasicGroupRecord` / `SupergroupRecord` population (`is_forum`, `member_count`, active usernames), `birthdate` / `bot_description` / basic-group `members` in `load_profile`, and paginated forum topics with `last_message` & `draft` (`a20fc1c`, `#39`).
- [x] 27.5 Implement real sticker sets (`Recent` + installed packs with `access_hash` & real `InputMediaDocument` `send_sticker`), real chat-allowed & custom/paid reactions with single-emoji unreact preserving other own reactions, and all 12 `InlineResultKind` variants with preview/animation files (`66a5ac2`, `#40`).
- [x] 27.6 Add per-chat `InputNotifyPeer` overrides (preserving existing fields, `None` reset, and client-side `Mentions`/`PinnedMessages` overrides) and full live desktop updates via `grammers_client::update::desktop::DesktopUpdate` (drafts, dialog pins/reorder, folder moves, peer blocks, chat titles, forum topic pins/read/mute) (`76c7056`, `#41`).
- [x] 27.7 Fix `edit_message` media clobbering on caption edits (with regression test), paginate pinned messages (>50) and blocked senders (>100 with chat/channel title resolution), and map `device_kind` + `is_password_pending` in `active_sessions` (`1467aab`, `#42`).

### M28. Milestone 4: 1:1 UI parity with Telegram Desktop (`feat/m4-ui-parity`, `#43`–`#48`)

Decided with the user (QA selector, 2026-12-30): zero-dep lexical syntax highlighter in
`tgrs-core::syntax`, context-aware `Ctrl+K` (inserts `[text](url)` when composer is focused with
text or selection, otherwise focuses chat search), and Penpot MCP sync deferred.

- [x] 28.1 Interactive drag splitters (`4px`, double-click reset, `tdesktop` min/max bounds) and adaptive narrow-window single-column layout (`< 640px` with Back navigation) in `tgrs-app`, `tgrs-rune`, and `tgrs-gpui` (`a5beea2`, `#43`).
- [x] 28.2 Inline entity click targets (URL, email, phone, `@mention`, `#hashtag`, `/command`, formatted date), overlapping style merge, zero-dep lexical syntax highlighter (`tgrs-core::syntax`, 15 languages) + code block Copy buttons, and collapsible expandable blockquotes (`24e4373`, `#44`).
- [x] 28.3 Grouped media album collage mosaic layout (`2..=10` items folded into one bubble with per-tile click targets) and real circular incoming sender profile photo avatars across `tgrs-core`, `tgrs-engine`, `tgrs-tdlib`, `tgrs-app`, `tgrs-rune`, `tgrs-gpui`, and `tgrs-ratatui` (`0941f67`, `#45`).
- [x] 28.4 Quote-reply wire protocol (`TextQuote` / `quote_text` + `quote_offset`), forward options (`drop_captions`, destination forum topic, optional comment), replace sent media (`edit_message_media`), Pin confirmation dialog (`Pin silently` / `Only for me`), and media context menu (`Copy image`, `Copy filename`, `Show in folder`) across Linux & Windows (`34bf95d`, `#46`).
- [x] 28.5 In-chat search sender & date filters (`from:@user`, `after:`/`before:`/`on:YYYY-MM-DD`, quick date tabs), unread reactions counter + `♥` corner jump button, and official `tdesktop` shortcuts (`Ctrl+Tab`/`Ctrl+Shift+Tab` MRU history, `Ctrl+Alt+Home`/`End`, `Ctrl+Q`/`Ctrl+W`, `Ctrl+U`, `Ctrl+Shift+>`/`N`, context-aware `Ctrl+K`) (`8123aa3`, `#47`).
- [x] 28.6 Headless composer autocomplete (`@mentions`, `#hashtags`, `/commands`, 100+ `:emoji:` shortcodes), WebPage link preview controls (`Disable`, `Above text`, `Small`), configurable `send_with_ctrl_enter` setting, and `SendAsPrompt` media spoiler toggle + album item reorder (`20d23cd`, `#48`).

### M29. Milestone 5: Easy-to-Add Feature Parity — Opt-In (`feat/m5-opt-in-features`, `#49`–`#53`, `#75`)

Decided with the user (QA selector, 2026-12-30): all six M5 features are **off by default**
behind granular Cargo features (`timed-ttl`, `contacts`, `scheduled-messages`, `bot-keyboards`,
`extended-profile`, `tdesktop-theme`), and `.tdesktop-palette` / `.tdesktop-theme` + Cloud Theme
Editor live in a dedicated pure-Rust workspace crate `crates/tgrs-tdesktop-theme` using a bounded
Store/Deflate ZIP codec on `flate2` (zero new third-party dependencies).

- [x] 29.1 Opt-in `timed-ttl` (`#49`): timed mute durations (`1h`/`8h`/`2d`/`Forever`/`Unmute`), per-chat auto-delete TTLs, global default auto-delete + account self-destruct TTL settings, and outgoing message `Seen by` read-receipt list (`60bd823`).
- [x] 29.2 Opt-in `contacts` (`#50`): searchable Contacts book modal (`Ctrl+J`), add/import/delete/share contacts, and incoming/outgoing shared contact cards (`c9d83e0`).
- [x] 29.3 Opt-in `scheduled-messages` (`#51`): scheduled messages (date/time, relative `+15m`/`+2h`/`+1d`, and send-when-online), pending scheduled list (`Send now` / `Delete`), and local Message Stash (`Ctrl+S` + restore drawer) (`6ea70f5`).
- [x] 29.4 Opt-in `bot-keyboards` (`#52`): inline keyboard buttons (`Callback` with `messages.getBotCallbackAnswer` toast/URL, `Url`, `CopyText`, `SwitchInline`), custom reply keyboards (with one-time dismissal), and empty-bot-chat `/start` CTA (`d878202`).
- [x] 29.5 Opt-in `extended-profile` (`#53`): connected Telegram Login Widget websites (`WebSessions`), scannable `t.me` Profile QR code, birthday/personal-channel/profile-accent-color editor, and screen-privacy phone number masking (`4296828`).
- [x] 29.6 Opt-in `tdesktop-theme` (`#75`): new workspace crate `crates/tgrs-tdesktop-theme` (`.tdesktop-palette` parser/serializer with alias-cycle detection, bounded Store/Deflate ZIP `.tdesktop-theme` reader/writer with zip-bomb & CRC-32 guards, bidirectional `theme.toml` converter) plus Cloud Themes (`getThemes`, `installTheme`, `createTheme`, `updateTheme`, `saveTheme`) and Cloud Theme Editor (`3ccebf1`).

### M30. True 1:1 look, screen by screen: signing in (`feat/m9-ui-parity`, GitHub milestone M9, `#81`-`#85`)

Decided with the user (QA selector, 2026-12-30): the look of today stays the default; the look
of Telegram Desktop comes beside it and is chosen in `theme.toml` alone, applied when it is
saved. `base = "tdesktop"` lays a built-in theme file under the user's own, made of nothing but
public entries, so the two looks can be mixed entry by entry. Where Telegram Desktop shows the
paper plane (Telegram's logo, `docs/COMPLIANCE.md` §2.2) tgrs draws a mark of its own: a speech
bubble with a "t". Rune first, GPUI after its example, Xilem last.

```toml
base = "tdesktop"        # or "tgrs", the default

[sign_in]
layout = "page"          # or "card"
cover = true             # the coloured top of the start page
logo = "mine.svg"        # instead of tgrs's mark
start_at_once = true     # don't wait for the connection to show the start page
phone = "split"          # country, code and number; or "joined"
countries = "box"        # or "list"
numbered_steps = true    # under the QR code
wide_buttons = true
width = 300

[forms]
fields = "underlined"    # or "filled"; every form has them
text_size = 16

[qr]                     # every QR code
mark = true              # tgrs's mark in the middle
size = 180
margin = 12
radius = 8
```

What other screens need as well is a widget of `tgrs-rune-ui`, not a part of the sign-in screen:
the QR code (the profile's; later invite links, folder links, proxies), the box over a dimmed
window with a title, a search and buttons, the underlined field, the wide button, the link and
the spinner.

- [x] 30.1 The first connection is tried again until there is a network, in every look (`#82`).
- [x] 30.2 One `Qr` in `tgrs-app` for signing in, the profile and the terminal.
- [x] 30.3 `base`, `[sign_in]`, `[forms]` and `[qr]` in `theme.toml`, and the built-in `tdesktop` theme.
- [x] 30.4 The session's side: the start page at once, the split number, the wording.
- [x] 30.5 The widgets in `tgrs-rune-ui`, and tgrs's mark.
- [x] 30.6 `tgrs-rune` draws the page, the cover and the box of countries; the profile's QR code is a picture.
- [x] 30.7 Compared side by side with Telegram Desktop 7.5.4; the default look unchanged to the pixel.

Left for later: M31.

### M31. True 1:1 look: the rest of signing in (`feat/m9-ui-parity`, `#82`, `#86`, `#87`)

Asked for by the user (2026-12-30): what M30 left out, except Telegram's plane in the QR code.
Every new part is an entry of `theme.toml` as well, and the default look stays the same to the
pixel.

```toml
[sign_in]
code = "cells"           # a cell for each digit; or "field"
settings = true          # Settings in the corner of every page after the first

[motion]
pages = "slide"          # from one page of signing in to the next; or "none"
spinner = "breathing"    # the ring's length changes while it turns; or "steady"
```

- [x] 31.1 Whoever signs out can sign in again without starting tgrs anew.
- [x] 31.2 `[motion]`: the pages slide, the ring's length changes.
- [x] 31.3 `#86` The code in cells, the password's and the name's page.
- [x] 31.4 `#87` Settings before signing in: what works without an account.
- [x] 31.5 `[sign_in]`, `[forms]` and `[qr]` in GPUI, then in Xilem.

### M32. True 1:1 look: the main window (`feat/m9-ui-parity`, `#88`-`#105`)

The same rule: a difference between the looks is an entry of `theme.toml`, and
`assets/themes/tdesktop.toml` holds nothing else. Measured against the sources of Telegram
Desktop, for there is no screenshot of its chats. Rune first.

- [x] 32.1 Bugs of both looks: a message that never goes away (`#96`), letters without a font (`#98`).
- [x] 32.2 `#89` The sizes and fonts of the chat list, the header, the pinned message and the composer.
- [x] 32.3 `#90` The chat list: what kind of chat it is, who wrote, the colors of the open one.
- [x] 32.4 `#91` `#92` `#93` `#97` Messages: the time on the last line, no names in private chats, tails, dates.
- [x] 32.5 `#95` `#103` The buttons of the composer and the header.
- [x] 32.6 `#99` `#100` `#101` `#102` The main menu, menu icons, the folders and the archive, profiles.
- [x] 32.7 `#88` `#105` Rows of Settings, moving dots over spoilers.
- [x] 32.8 Photos, videos and albums from one edge of their bubble to the other.
- [x] 32.9 The same in GPUI and Xilem, and what was still different in all three: files, voice messages, stickers, video messages and large emoji.

`#94` asks for a pattern behind the messages, which the Night theme has none of: its picture is
one pixel of `#0e1621`, the color tgrs has there already.

### M33. True 1:1 look: what a chat does (`feat/m9-ui-parity`)

Found while M32 was compared with the sources of Telegram Desktop, in all three GUIs at once.

```toml
[chat]
bot_buttons = "wide"     # rows from side to side under the bubble; or "chips"
corner_buttons = "icons" # with how many are unread at the top; or "signs"
selection = "bubbles"    # colors the bubble, with a mark at the right; or "rows"
selection_bar = "filled" # the buttons for selected messages; or "chips"
```

- [x] 33.1 The buttons of bots, under a message and in place of the composer.
- [x] 33.2 Selected messages, and the buttons for them.
- [x] 33.3 The round buttons over the corner of the messages.
- [x] 33.4 Bugs found on the way: albums selected in part, presses that opened a picture while messages were selected.

### M34. What moves: stickers and GIFs (`feat/m9-ui-parity`)

Asked for by the user (2026-12-31): animated stickers don't move. In both looks, for it is no
matter of the look; only stickers and GIFs, not video messages and not videos (the user's
choice). Nothing is played by the toolkits: one player in `tgrs-app` gives all three GUIs the
frame that is due, at the size it is shown in, and only of what is on the screen.

```toml
# config.toml
[media]
autoplay = true          # stickers and GIFs move by themselves; false for still pictures
```

| Sticker or GIF | Drawn by | Without it |
| -------------- | -------- | ---------- |
| `.tgs` (animated) | `tgrs-lottie`, a new crate that only `tgrs-app` uses | |
| `.webm` (video) and GIFs, which are MP4 | the installed program `ffmpeg`, frame by frame through a pipe | the still picture |
| `.gif` | the crate `image` | |

- [x] 34.1 `tgrs-lottie`: a sticker's frames, compared with the engine of Telegram Desktop.
- [x] 34.2 The player in `tgrs-app`, and `[media] autoplay`.
- [x] 34.3 Stickers and GIFs move in Rune: in the chat and in the panel to choose them from.
- [x] 34.4 The same in GPUI.
- [x] 34.5 The same in Xilem.
- [x] 34.6 `ffmpeg` is documented as what it is: useful, not needed.

### M35. True 1:1 look: what is left (`feat/m9-ui-parity`)

What M32 to M34 leave different and needs no feature tgrs doesn't have. As before, a difference
between the looks is an entry of `theme.toml`, in the three GUIs.

- [x] 35.1 Albums: the tiles are laid out by the rules of Telegram Desktop.
- [x] 35.2 Reactions to choose from are in a strip over the message's menu.
- [x] 35.3 A ring shows how much of a file or a picture is loaded.
- [x] 35.4 The time on a picture, a sticker or a large emoji is seen under the pointer only.
- [x] 35.5 The chat list shows up to three pictures of an album, and what all of it is.
- [x] 35.6 `[motion]` in GPUI and Xilem: the pages of signing in, the ring, and notices, which fade.
- [x] 35.7 Selected stickers are colored, and large emoji in Xilem: Rune and GPUI have no way to color
  the letters of a font that has its own colors.
- [x] 35.8 A dot on voice and round video messages that nobody has played. One is taken away when the
  message is opened in tgrs, but Telegram isn't told that, so it can come back.
- [x] 35.9 "Forward" and "Delete" in the menu of an album concern all of it.
- [x] 35.10 Nothing moves in Xilem when the desktop asks for less motion (Linux; Rune and GPUI ask it
  themselves).
- [x] 35.11 The menu of a message has the entries of Telegram Desktop, in their order.
- [x] 35.12 A box over the window asks before something is deleted, left or pinned.
- [x] 35.13 `[motion] chat`: the bar for selected messages, their marks and the buttons over the
  corner slide in Rune and GPUI.
- [x] 35.14 The same in Xilem.
- [x] 35.15 `[sizes] "cornerButton.after"`: how far up the messages are scrolled until the button to
  the end is there; GPUI showed it only after every loaded message was seen.
- [x] 35.16 `[chat] previews`: a picture that isn't loaded yet is blurred.
- [x] 35.17 `[chat] beside`: a button to forward a post of a channel beside it.
- [x] 35.18 The same entry: a button to reply and one to react, at the corners of the message under
  the pointer.
- [x] 35.19 The ring of something that is loaded grows by and by.
- [x] 35.20 Animated stickers are drawn by `vello_cpu`, four times faster, and no file stops it.
- [x] 35.21 `[motion] press`: a press makes a wave in the button.
- [x] 35.22 `[window] frame`: a bar by tgrs with the buttons of the window, instead of the desktop's.

### M36. Theme extras: `[[decorations]]`, `[icons] dir`, and opt-in `[sounds]` (`feat/m9-ui-parity`)

Decided with the user (QA selector, 2026-12-30 & 2027-01-01):
- `[[decorations]]` in `theme.toml`: click-through image or animated overlays (`.png`, `.jpg`,
  `.webp`, `.gif`, `.tgs`, `.webm`, `.mp4`, bounded to max 16 per theme) anchored or tiled behind
  or above `chat`, `chats`, `folders`, or `window` panes, reusing `tgrs-app::player` (`Stage`)
  so animated decorations play uniformly across `tgrs-rune`, `tgrs-gpui`, and `tgrs-xilem` (with
  static fallback when `playback` is off or for still images).
- `[icons] dir = "./icons"` extending `[icons]` in `theme.toml` to scan a folder for `<name>.svg`
  drop-ins (bounded to 64 KiB per SVG) while keeping per-icon overrides, `own`, and `line_width`
  intact across all three GUI frontends.
- `[sounds]` in `theme.toml`: directory (`dir = "./sounds"`) and/or per-event sound overrides
  (`receive`, `send`, `mention`, `click`, `"none"` to mute) plus `volume`, played behind opt-in
  Cargo feature `theme-sounds` (using `rodio`, off in `default`, enabled in
  `.github/workflows/deploy.yml`). When `[sounds]` supplies `receive`/`mention` and
  `theme-sounds` is enabled, it plays in-app and suppresses the OS notification daemon sound for
  that alert (muted chats and silent messages stay silent).

- [x] 36.1 Theme schema (`tgrs-app::theme::{decorations, icons, sounds}`): layered `base`-aware parsing, bounds validation, and unit tests for `[[decorations]]`, `[icons] dir`, and `[sounds]`.
- [x] 36.2 Opt-in `theme-sounds` (`tgrs-app::sound` on `rodio` + `notifier` suppression + `Backend`/`Session` triggers wired across all 4 frontends).
- [x] 36.3 `[[decorations]]` rendered across `tgrs-rune`, `tgrs-gpui`, and `tgrs-xilem` with animated playback via `tgrs-app::player`.
- [x] 36.4 Docs (`examples/theme.toml`, `docs/USAGE.md`, `README.md`), `.github/workflows/deploy.yml` (`theme-sounds`), `CHANGELOG.md`, and full `scripts/gates.sh`.

## Progress

- `1deb638`: Plan and architecture decision recorded on `refactor/architecture-rework`.
- `251feae`: Moved all crates under `crates/`, moved `docs/CRATES.md` -> `crates/README.md`, renamed binaries and design systems by toolkit.
- `49dfc38`: Split `libtgrs` into `tgrs-core` (zero `tdlib-rs` / IO) and `tgrs-tdlib` (conversion + client/store adapter).
- `231c67c` & `488963f`: Extracted shared `tgrs_app::bridge` (live + demo) and deleted ~3,800 lines of duplicated backend/demo code from `tgrs-gpui` and `tgrs-xilem`.
- `7f99490` & `d9fe7c8`: Modularized `tgrs-xilem-ui` into per-component directory modules and `tgrs-xilem` into `screens/`.
- `232ec83` & `fdf56e7`: Extracted `tgrs-gpui-ui` design system crate (completing 9-crate graph) and broke up `tgrs-gpui/src/app.rs` (4,122 lines) into `app/` and `screens/`.
- `7edd5c7` & `024d26e`: Added Shared Media browser, online presence indicators, Report, and Shortcuts & Guide across `tgrs-xilem` and `tgrs-gpui`.
- `8b126df` & `da8b742`: Updated architecture docs/CI and passed `fmt`, `typos`, `crates`, `clippy` (minimal/default/full), `doc`, and `test default`.
- `9b43978`: Added `BackendCommand::CopyText` & `ForwardMessages { send_copy }`, and fixed swapped `(to_chat_id, from_chat_id)` in `tgrs-app`.
- `28d87dd`, `2bf3311`, `5d13c28`: Added `SelectableText`, inline/multi-select copy, searchable ForwardPicker, reply/search/pinned jump-to-message, clickable reactions, `ChatFolderFilter` tabs, Chat Info quick actions, Edit Profile drawer, and scroll-to-bottom button in `tgrs-gpui`.
- `8e26d05`: Brought `tgrs-xilem-ui` & `tgrs-xilem` to matching `tdesktop` interaction parity (selectable bubble text, multi-select bar, copy, searchable ForwardPicker with `send_copy`, clickable reactions, reply/search/pinned jump-to-message, 6 folder tabs).
- `f8e8ac8`: Reported real `device_model` & `system_version` and documented `my.telegram.org` `api_id` for `tdlibexample`.
- `3d67653` & `15e9eef`: Implemented RAM optimizations (`app.low_memory`, 1 Tokio worker, `Store` full-info eviction, bounded image/GIF caches with chat-switch eviction, and explicit `gui.font_family` wiring).
- `efb3fae` & `2516018`: Audited `tdesktop` into `docs/TDESKTOP_UI_SPEC.md` and `design/tokens.json`, created the 6-board Penpot workspace (`tgrs-night` tokens), and recorded the `ashpd`-only media rule (no in-app media viewer).
- `a50736f`, `422adaa`, `e2701cc`, `3b865bd`: Matched Penpot 68px vertical Folders Rail, 44px Pinned Message Strip, Unread divider, 33px incoming group avatars, corner badges, Members list, tabbed Emoji/Stickers/GIFs popover, `tdesktop` shortcuts in GPUI, Xilem parity, and Ratatui folder tabs (`[` / `]`) + multi-select (`v`).
- `57fb15f`, `743e4e4`, `f5ac2ff`, `ceb8b9f`: Deep `tdesktop` behavioral parity passes — `ForwardOrigin` headers, `ReplyReturnStack` (`↩` / `Ctrl+Click` `↓`), `MovePinnedChat`, TDLib `parseMarkdown` + GPUI `Ctrl+B/I/Shift+X/M/P` formatting shortcuts, Quote & Reply, smart `Ctrl+V` non-text attachment paste, window drag-and-drop (`ExternalPaths`), `SendAsPrompt` captions, rich formatted entity rendering (`bold`, `italic`, `underline`, `strikethrough`, `code`, `link`, `mention`, click-to-reveal `spoiler`), `Copy code`, cross-chat global message search, and real unread-mention (`@`) jump.
- 4.4: `tgrs_app::bridge` runs every frontend's requests: `Connection` (sign-in, database key), `Backend` (commands in ordered queues, events back). The TUI's run loop lost its own copies of them (about 1,600 lines with keychain and media helpers); a chat's commands, their labels and why one doesn't apply moved to `tgrs-core`.
- 5.1: `tgrs_app::assets`: `Icon` (SVG and terminal glyph) and `Tokens` (colours, sizes with `gui.font_size` and `gui.compact_mode` applied); the design systems take both as plain values. The TUI got `--demo` (`7d1e876`).
- 4.5: The TUI runs on the shared session: `Session` holds its panes' and popups' state, one popup component draws every overlay and menu, and seventeen popup screens went (about 3,500 lines). It gained the GUIs' global search, next mention, Saved Messages, inline bots, emoji and GIF tabs, and shared media. Its tests drive the whole app over the demo backend.
- 6.1: `tgrs_core::i18n` (now `tgrs-i18n`) and `t!`: about 600 texts of every crate moved to `assets/locales/en/*.ftl`, with tests that every key exists, is used and gets its arguments. The design systems lost the few texts they had.
- 7.1: `tgrs-gpui` draws its text boxes, buttons, menus, popover, tabs and scrollbars with `gpui-component`, themed from the tokens (`install_theme`); the 850-line `TextInput` went. The composer grows with its text, menus work with the keyboard, the password is hidden. The keyboard shortcuts and the composer's keys are the session's (`session::shortcuts`), and Xilem has them.
- 8.1: `tgrs-egui` draws every screen of the session with `tgrs-egui-ui`: styled and selectable message text, menus at the pointer, picker, drawer, topics, shortcuts. `tgrs_app::fonts` also gives font files, and there are two new icons, `eye` and `eye_off`.
- 9.1: `tgrs-rune` draws every screen of the session with `tgrs-rune-ui`, on a pinned revision of Rune. Rune had every widget needed (text editor, virtual list, menus' focus, text selection), so the design system only gives them their look.
- 10.1–10.5 (`b5e8672`..`912d706`): Telegram API terms compliance (`docs/COMPLIANCE.md`, removed online/typing toggles, unofficial notice + `recover@telegram.org`, default-on `sponsored-messages` feature across all 5 frontends); backend-neutral `tgrs-core::store::Store` and `tgrs-client` facade with zero `tdlib-rs` leakage; new `tgrs-engine` crate (keychain AEAD crypto, `rusqlite` + optional `turso` DB, flood-wait scheduler, file cache with expired-ref refresh, update applier, `MtprotoTransport`, `EngineClient`, sanitized TDLib-parity replay harness) wired behind optional `grammers` & `turso` features while keeping `tdlib` default; full audit recorded in `docs/AUDIT.md`.
- 11.1–11.7: `tgrs-app` has one `cfg` for the system, in `lib.rs`. Checked: every gate but `deny` (zbus 5 of GPUI and Xilem has RUSTSEC-2026-0724 and no fixed version; `master` fails too); the services against a fake portal and notification server on a private bus; clippy for `x86_64-pc-windows-msvc` of `tgrs-rune` and the crates below it, without a storage feature. Not run on Windows. Found, and there before: `login_stops_when_input_ends` crashes in TDLib at exit in about one of eight runs under load, and quitting doesn't close the portal's file dialog, for `ashpd` waits for the answer in `send`.
- After M11: the new commits of PR #19 (the TUI on Windows, every GUI documented there) are merged. `deny` passes: `patches/zbus` is zbus 5.19.0 with the fix of RUSTSEC-2026-0724 (`ad84367`), to be removed once GPUI and Xilem are on zbus 6.
- 12.1–12.3: Checked: clippy for `x86_64-pc-windows-msvc` of the whole workspace and its tests, but `tgrs-tdlib`, as the CI job runs it; the workflows with `actionlint`; the default release build of `tgrs-ratatui` doesn't link TDLib. Not run yet: the tests, the linking and the programs on Windows. Found while reading the API terms again: `tgrs-engine` keeps received self-destructing media (docs/COMPLIANCE.md §1).
- 13.1–13.5 (`ec7c393`..`c5d740a`): Checked: updates, deletions, timers, a lost connection and the next run's start against the fake server, and each of these tests without its fix; the storage tests with SQLite and Turso. Not run yet: anything against Telegram (13.6).
- 14.1–19.4 (`b5025cd`..`adfe4f1`): One `theme.toml` for all five frontends, applied when it is saved. Checked: the release binaries over the demo in a scratch home, the GUIs in a headless compositor and the TUI in a terminal emulator, with a theme saved while they ran that moves, resizes and hides panels, lists buttons and changes colors, fonts and the background; themes with mistakes and one that is no TOML; the tests of each frontend over its whole app. Not run: anything against Telegram, and Windows.
- 20.1–24.5 (`f6a4946`..HEAD on `feat/selpats-backport`): Backported and reworked selected `selpats/tgrs` improvements under `AGPL-3.0-or-later` with zero new binary assets or file formats, and purged `assets/fonts/signs.ttf` (replaced with `check.svg`, `check_double.svg`, `star.svg` across all four GUIs): Windows time zones (`jiff` `tzdb-bundle-platform`), `rune-runtime-paint` dev profile override, `tgrs-core::countries`, sign-in detours/resend + `grammers` 5-min QR timeout fix, richer view-model metadata, shared multi-step sign-in with country picker across all four GUIs (keeping show-password toggle), reversible `theme.toml` UX defaults (`bubble_tails`, `group_window_secs`, `[panels.status] style = "toast"`, `[panels.info] mode = "modal"`, `[panels.chats] topics_avatar_strip = true`), categorized Settings with back navigation, menu icons, and right-click Send without sound across `tgrs-rune`, `tgrs-egui`, `tgrs-gpui`, and `tgrs-xilem`. Checked: full `scripts/gates.sh` (`fmt`, `typos`, `crates`, `deny`, `clippy` and `test` at minimal/default/full, `doc`), `scripts/stress.sh 20` + 20x `tgrs-egui`, and release `tgrs-ratatui --demo` in a scratch home. Not run: live Telegram sign-in/account traffic and Windows.
- 25.1–25.5 (`cdb2b60`..`b15833c` on `fix/m1-critical-security`): Completed code and test work for GitHub Milestone `M1` (`#25`–`#29`): fixed `tgrs-tdlib` `secret_chats` flag (`cdb2b60`), implemented real `privacy_settings` / `set_privacy_rules` RPCs (`a356658`), fixed `report_chat`, Layer 237 `email_login`, `next_unread_mention`, `forward_messages` count, and basic-group `leave_chat` (`767e17b`), encrypted all `engine.db` cached tables (`chats`, `users`, `topics`, `messages`, `send_queue`) with ChaCha20-Poly1305 AEAD across `rusqlite` and `turso` with key rotation and v2 -> v3 migration (`f84e6a4`), and added the `#[ignore]` live integration harness (`b15833c`). Not run: live Telegram account traffic (25.6, requires maintainer `api_id`/`api_hash`) and Windows.
- 26.1–26.5 (`0345dd6`..`a9837ff` on `feat/m2-polish`): Completed Milestone 2 (`#30`, `#31`, `#32`, `#33`, `#35`; `#34` deferred): purged `tgrs-egui`/`tgrs-egui-ui` (17 workspace crates), eliminated `login_stops_when_input_ends` TDLib exit crash (60/60 parallel runs passing vs 3/60 SIGSEGV/SIGABRT before), wired real XDG portal `Request.Close` cancellation on app quit, added GPUI window-wide drag-and-drop & inline `[fonts.code]` sizing, persistent connection-state banner across TDLib/`tgrs-engine` + `tgrs-rune`/`tgrs-gpui`, in-UI Settings Log Out with 2-step confirmation, Ratatui hidden/toggleable spoilers + forward headers + link previews + `group_window_secs` + interactive sponsored card + `Up`-to-edit, and Windows clickable toast callbacks. Not run locally: Windows runtime (verified via Windows MSVC CI).
- 27.1–27.7 (`027647e`..`1467aab` on `feat/m3-engine-parity`): Completed Milestone 3 (`#36`–`#42`) alongside `Gigas002/grammers#17` (`#8`–`#13`): bumped `tdlib-rs` to `1.8.73`, pinned `grammers-*` to `ca2563f`, delegated `RequestScheduler` to `grammers_client::scheduler::RequestScheduler`, wired opt-in off-by-default `cdn` downloads across the workspace, and closed all 10 `tgrs-engine` vs. `tgrs-tdlib` workflow gaps (Layer 237 entities & Markdown, multi-file albums with filenames/MIME & `silent`, >100 dialog pagination + upfront `is_forum`/group/profile metadata + paginated topics, real stickers & chat-allowed/custom/paid reactions with per-emoji unreact + all 12 inline result kinds, per-chat notification overrides + full `DesktopUpdate` live sync, `edit_message` media preservation, paginated pinned/blocked lists, and `active_sessions` device kind/password pending). Not run locally: live Telegram traffic and Windows runtime.
- 28.1–28.6 (`a5beea2`..`20d23cd` on `feat/m4-ui-parity`): Completed Milestone 4 (`#43`–`#48`): resizable panel splitters & adaptive `<640px` narrow layout, clickable inline entities + zero-dep `tgrs-core::syntax` code highlighting + expandable blockquotes, grouped album collage mosaic + real circular incoming sender avatars, quote-reply wire protocol (`TextQuote`) + forward options (`drop_captions`, forum topic, comment) + `edit_message_media` + Pin confirmation dialog + `Copy image`/`Copy filename`/`Show in folder`, in-chat search sender/date filters + unread reactions `♥` corner button + `tdesktop` shortcuts (MRU `Ctrl+Tab`, `Ctrl+Alt+Home/End`, `Ctrl+Q/W`, `Ctrl+U`, `Ctrl+Shift+>/N`, context-aware `Ctrl+K`), and composer `@`/`#`/`/`/`:` autocomplete + WebPage link preview controls + `send_with_ctrl_enter` + `SendAsPrompt` spoiler/reorder. Not run locally: live Telegram traffic and Windows runtime.
- 29.1–29.6 (`60bd823`..`3ccebf1` on `feat/m5-opt-in-features`): Completed Milestone 5 (`#49`–`#53`, `#75`) with six granular Cargo features (`timed-ttl`, `contacts`, `scheduled-messages`, `bot-keyboards`, `extended-profile`, `tdesktop-theme`) and new workspace crate `crates/tgrs-tdesktop-theme` (18 crates total). Not run locally: live Telegram traffic and Windows runtime.
- Audit 3 & `v0.5.0` release (`c0eaceb`, `#80`): Completed whole-workspace security, correctness, and performance audit (`docs/AUDIT.md`), promoted `cdn` and core M5 features (`timed-ttl`, `contacts`, `scheduled-messages`, `bot-keyboards`, `extended-profile`) to `default`, moved `jxl` to opt-in, updated `.github/workflows/deploy.yml` to ship all features except `tdlib`/`turso`, filed `#79` (M6) for `tgrs-ratatui` `Session` view-model migration, and bumped workspace crates to `0.5.0`.
- 30.1–30.7 (`c036e11`..`2282335` on `feat/m9-ui-parity`, `#81`–`#85`): `base = "tdesktop"` and the entries `[sign_in]`, `[forms]` and `[qr]` of `theme.toml` give `tgrs-rune` Telegram Desktop's screens to sign in with (the start page with its cover, the QR code, the phone number with its countries), whole or part by part, while it runs. The first connection is tried again until there is a network, in the graphical frontends (the terminal says what is wrong and ends, as before); a real process without one was seen to connect a second after there was a listener. Found on the way and fixed: QR codes of profiles that couldn't be scanned, a renewed QR code that changed the open page, a refused number that was lost. Compared with screenshots of Telegram Desktop 7.5.4 (1280×800): within 2 px on the start page, the QR code and the phone number. The default look of seven screens is the same to the pixel as before. Not checked: signing in to the live Telegram. A ring that waits always has the same length, while Telegram Desktop's grows and shrinks, and pages change without its slide.
- 31.1–31.4 (`fe9a4d7`..`33e93ef`): Signing in again after signing out, `[motion]`, the code in cells, the pages for the password and the name, Settings before signing in. Compared with the sources of Telegram Desktop, for there are no screenshots of these pages. Left out: "Forgot password?", a photo on the page for the name, and the language and the interface scale in Settings. Not checked: signing in to the live Telegram.
- 32.1–32.8 (`59dd537`..`cf8b657`): Every difference between the two looks of the main window is an entry of `theme.toml`, drawn by `tgrs-rune`. Compared with a picture painted by a script from the numbers and the palette of Telegram Desktop's sources, for there is no screenshot of its chats: positions and colors are the same, the width of a line of text differs by 1 to 2 %, for the text engines differ. After each step 14 scenes of the default look were compared with those of `4fa8704`: the same to the pixel, but for a noise of up to 2 of 255 in two menus. Left different: reactions are in the message's menu and not in a pill over it, a call and voice messages have no buttons (tgrs has neither), and the icons are drawn anew.
- 31.5 (`857230a`..`a56f047`): `tgrs-gpui` and `tgrs-xilem` draw the screens to sign in with as `tgrs-rune` does, but for `[motion]`, which is Rune's only. The screens of `tgrs-xilem` have tests that lay out, type and click through the whole app, in Masonry's own harness. Found on the way and fixed in Xilem: a password that was readable while it was typed, words that left the card, icons blurry on dense screens. The default look of these screens is the same to the pixel in GPUI and moved by some pixels in Xilem. Left out there: a password can still be copied out of its field.
- 32.9 (`9e61583`..`5ab4c0e`): The main window in `tgrs-gpui` and `tgrs-xilem`, whose default look moved by some pixels to the sizes of `tgrs-rune` (`docs/DECISIONS.md`). New entries in all three: `[chat] files` (a circle, the title of a song, the waveform of a voice message, the files of an album under each other), `[chat] amounts`, `[chat] bare` (stickers, video messages and up to three emoji without a bubble) and small pictures in the chat list. Emoji are in color in both. Compared with pictures painted from the numbers of Telegram Desktop's sources and with `tgrs-rune`, scene by scene. Left different: nothing plays inside tgrs, so there is no played part of a waveform and no ring of a download; stickers, video messages and emoji don't move; a sticker shows its time always, not only under the pointer; the chat list has one picture of an album, not three; albums that mix files with photos stay tiles.
- 33.1–33.4 (`013d680`..`7ece74a`): In the three GUIs, compared as above. The mark of a selected message differs from a painted one by 0.6 (Rune), 1.3 (GPUI) and 1.8 (Xilem) of 255 on average. The default look: the same to the pixel in Rune and GPUI, the edge of one button by half a pixel in Xilem. Left different: nothing fades or slides in, stickers and large emoji aren't colored when they are selected, and one picture of an album can't be selected by itself. The moving dots over a spoiler cost 48 (Rune), 62 (GPUI) and 142 (Xilem) ms of CPU time for each second they are on the screen, against 2, 6 and 4 without one (release builds, 1280×800). Not checked for all of M31 to M33: anything against the live Telegram, and Windows.
- 34.1–34.6 (`ec2cbac`..`be9fd0c`): Every `.tgs` of Telegram Desktop's sources drawn and compared with its own engine (docs/DECISIONS.md). In a headless window with all of them moving, for each second: 56 to 302 ms of one core, 0 to 4 when nothing moves. Not checked: stickers of a live account.
- 35.1–35.22 (`56f0b91`..HEAD): Looked at in headless windows of the three GUIs beside Telegram Desktop's sources and sizes, with slowed motion for what moves. The default look has none of it. Left different: large emoji and video messages stand still, custom emoji are plain ones, menus in GPUI are there at once, nothing glares on a bot's button that waits, and the button to react doesn't grow as the pointer comes near. Not checked: anything against the live Telegram, and Windows.
- 36.1–36.4 (`394c170`..HEAD on `feat/m9-ui-parity`): Merged and completed theme extras matching M9's layered `base` theme and `tgrs-app::player` architecture: `[[decorations]]` (up to 16 click-through static/animated overlays across `chat`/`chats`/`folders`/`window` panes in `tgrs-rune`, `tgrs-gpui`, and `tgrs-xilem`, animating `.gif`/`.tgs`/`.webm`/`.mp4` via `Stage`), `[icons] dir` folder auto-discovery alongside per-icon SVG overrides, and opt-in `theme-sounds` (`[sounds]` WAV/OGG/FLAC/MP3 packs via `rodio 0.23` across all 4 frontends, suppressing OS notification sound when `receive`/`mention` is overridden, enabled in `.github/workflows/deploy.yml`).
