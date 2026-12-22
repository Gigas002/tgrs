# Telegram Desktop (`tdesktop`) UI & Interaction Parity Spec

This document is the shared UI and interaction specification audited directly against the
official `tdesktop` source tree (`Telegram/SourceFiles/` and `Telegram/Resources/`).
It serves as the single reference for bringing `tgrs-gpui`, `tgrs-xilem`, and `tgrs-ratatui`
(within terminal constraints) to real Telegram Desktop parity, and pairs with
[`assets/tokens/telegram-night.json`](../assets/tokens/telegram-night.json) for Penpot design-system sync.

Status key:
- `[x]` Implemented and wired
- `[~]` Partially implemented (gap noted)
- `[ ]` Not yet implemented
- `N/A` Not applicable to a terminal UI

---

## 1. Shared Design System & Penpot Sync

- **Token source**: [`assets/tokens/telegram-night.json`](../assets/tokens/telegram-night.json) contains exact W3C DTCG
  color & dimension tokens extracted from `tdesktop`:
  - `Telegram/Resources/night.tdesktop-theme` (`colors.tdesktop-theme`)
  - `Telegram/SourceFiles/dialogs/dialogs.style` (`dialogsRowHeight = 62px`)
  - `Telegram/SourceFiles/ui/chat/chat.style` (`msgMaxWidth = 430px`, `msgMinWidth = 160px`,
    `msgPhotoSize = 33px`, `msgPadding = 11x8px`, `bubbleRadiusLarge = 16px`)
  - `Telegram/SourceFiles/info/info.style` (`topBarHeight = 54px`, `infoMinimalWidth = 324px`)
  - `Telegram/SourceFiles/window/window.style` (`columnMaximalWidthLeft = 540px`,
    `columnMinimalWidthMain = 380px`, `columnMinimalWidthThird = 292px`)
- **Penpot workflow**: Import `assets/tokens/telegram-night.json` directly into Penpot Tokens (or connect a
  Penpot MCP server in the agent environment) so all three `tgrs-*-ui` crates (`tgrs-gpui-ui`,
  `tgrs-xilem-ui`, `tgrs-ratatui-ui`) derive their palette, spacing, radii, and component
  anatomy from one shared specification.
- **Zero bundled fonts**: All frontends use system fonts only, configured via
  `[gui].font_family` in `config.toml` (never bundled inside binaries).

---

## 2. Window Shell & Layout (`window/window.style`, `mainwindow.cpp`)

| Feature / Component | `tdesktop` reference | `tgrs-gpui` | `tgrs-xilem` | `tgrs-ratatui` | Notes |
| --- | --- | --- | --- | --- | --- |
| 2-column (Sidebar + Chat) layout | `MainWidget` | `[x]` | `[x]` | `[x]` | |
| Persistent 3rd column (Right Info Panel) on wide windows | `info_wrap_widget.cpp` (`columnMinimalWidthThird = 292px`) | `[~]` | `[~]` | `N/A` | Currently opens as overlay drawer; should dock as persistent 3rd column when width >= 1100px |
| Resizable sidebar splitter (`ResizeArea`) | `ui/resize_area.h` | `[ ]` | `[ ]` | `[ ]` | Currently fixed to `gui.sidebar_width` |
| Dedicated vertical left Folders Rail (68px `#0E1621`, `☰`, 6 folders, unread badges) | `window_filters_menu.cpp` (`sideBarBg = #0e1621`) | `[x]` | `[x]` | `[x]` | Vertical 68px rail in GPUI & Xilem; `[` / `]` folder tabs bar in Ratatui |
| Forum topics sub-column | `dialogs_main_list` + forum topics | `[x]` | `[~]` | `[x]` | GPUI has dedicated topics sub-column; Xilem uses overlay |
| Multi-account switcher in Main Menu | `tray_accounts_menu.cpp`, `Command::ShowAccount1..6` | `[ ]` | `[ ]` | `[ ]` | Single TDLib session per `database_dir` |

---

## 3. Sidebar & Chat List (`dialogs/`)

| Feature / Component | `tdesktop` reference | `tgrs-gpui` | `tgrs-xilem` | `tgrs-ratatui` | Notes |
| --- | --- | --- | --- | --- | --- |
| Virtualized chat list (62px rows) | `dialogs_inner_widget.cpp` | `[x]` | `[x]` | `[x]` | |
| Avatar + deterministic color initials + online dot | `dialogs_row.cpp`, `userpic_view.cpp` | `[x]` | `[x]` | `N/A` | |
| Unread badge (blue active vs gray muted) + `@` mention badge | `ui/unread_badge.cpp` | `[x]` | `[x]` | `[x]` | |
| Red `Draft:` prefix + timestamp + outgoing `✓` / `✓✓` | `dialogs_row.cpp` (`dialogsDraftFg = #ff525d`) | `[x]` | `[x]` | `[x]` | |
| Local chat filter search bar | `dialogs_widget.cpp` | `[x]` | `[x]` | `[x]` | |
| Global search (public `@username`, messages across all chats) | `dialogs_search_posts.cpp`, `dialogs_search_tags.cpp` | `[x]` | `[x]` | `[~]` | GPUI & Xilem have cross-chat global message search + `@username` finder; Ratatui has `@username` finder |
| Built-in folder filter tabs (`All`, `Unread`, `Personal`, `Groups`, `Channels`, `Archive`) | `dialogs_widget.cpp` | `[x]` | `[x]` | `[x]` | |
| Server-synced custom Telegram Chat Folders + edit/create | `settings_folders.cpp` | `[ ]` | `[ ]` | `[ ]` | Needs TDLib `chatFolder` updates & commands |
| Right-click chat context menu (Mute, Pin, Archive, Mark read/unread, Clear history, Leave/Delete, Block, Report, Info) | `dialogs_inner_widget.cpp` | `[x]` | `[x]` | `[x]` | |
| Reorder pinned chats (Move pinned up/down) | `dialogs_pinned_list.cpp` | `[x]` | `[x]` | `[x]` | GPUI/Xilem menu actions + Ratatui `K`/`J` |
| Chat preview peek (`Ctrl+]`) | `history_view_chat_preview.cpp` | `[ ]` | `[ ]` | `N/A` | |

---

## 4. Chat Timeline & Message Interactions (`history/view/`)

| Feature / Component | `tdesktop` reference | `tgrs-gpui` | `tgrs-xilem` | `tgrs-ratatui` | Notes |
| --- | --- | --- | --- | --- | --- |
| Bottom-anchored virtualized timeline + auto load older | `history_view_list_widget.cpp` | `[x]` | `[x]` | `[x]` | |
| Per-day date separator pills (`Today`, `Dec 15`) | `history_view_service_message.cpp` | `[x]` | `[x]` | `[x]` | |
| Consecutive message grouping (10-min window, asymmetric bubble corners) | `history_view_message.cpp` | `[x]` | `[~]` | `[x]` | Xilem uses uniform corner radius (`CornerRadius` is scalar in Masonry 0.5) |
| Incoming group avatar column (bottom-left of last grouped message) | `msgPhotoSize = 33px` | `[x]` | `[x]` | `N/A` | 33px avatar anchored to last message in consecutive incoming group |
| Unread messages divider (`Unread messages`) | `history_view_element.cpp` | `[x]` | `[x]` | `[x]` | Driven by `last_read_inbox_message_id` |
| **Inline text selection & `Ctrl+C` copy** (drag, double-click word, triple-click all) | `history_view_copy_selection.cpp` | `[x]` | `[x]` | `[x]` | GPUI uses `SelectableText`; Xilem uses native Masonry `prose` |
| **Multi-select messages** (`Ctrl+Click`, drag across rows, "Select" menu, `v` in TUI) + top action bar (`Forward`, `Copy`, `Delete`, `Cancel`) | `history_view_top_bar_widget.cpp` (`SelectedState`) | `[x]` | `[x]` | `[x]` | Ratatui uses `v` (`Space` is leader key) |
| **Double-click message row to quick-reply** | `history_view_quick_action.cpp` | `[x]` | `[ ]` | `N/A` | Wire double-click quick action in Xilem |
| **Clickable reply quote -> jump & highlight original message** | `history_view_reply.cpp` | `[x]` | `[x]` | `[x]` | |
| Reply-return stack (jump back down after clicking a reply quote; `Ctrl+Click` for bottom) | `history_view_corner_buttons.cpp` (`pushReplyReturn`) | `[x]` | `[x]` | `[ ]` | Bounded 32-entry `ReplyReturnStack` in `tgrs-core` |
| **Pinned message strip bar** pinned under chat header (click to cycle pins, icon to list all) | `history_view_pinned_bar.cpp` | `[x]` | `[x]` | `[x]` | Persistent 44px strip in GPUI & Xilem |
| **Floating corner buttons**: Scroll-to-bottom (`↓`/`↩` + unread badge), Unread Mentions (`@`) | `history_view_corner_buttons.cpp` | `[x]` | `[x]` | `N/A` | Real TDLib `SearchMessagesFilter::UnreadMention` jump |
| **Clickable reaction pills** (toggle own reaction, highlight chosen) | `history/view/reactions/` | `[x]` | `[x]` | `[x]` | |
| Quick reaction strip at top of right-click message menu | `history_view_context_menu.cpp` | `[x]` | `[~]` | `[~]` | GPUI has inline emoji strip in context menu |
| Rich formatted text entities (bold, italic, underline, strikethrough, inline/pre code + Copy code, click-to-reveal spoilers, quotes, links, mentions) | `ui/text/`, `history_view_rich_quote.cpp` | `[x]` | `[~]` | `[x]` | GPUI renders all styled runs + click-to-reveal spoilers; GPUI & Xilem have Copy code; TDLib `parseMarkdown` runs on send/edit/caption |
| Media lightbox / in-app photo & video viewer | `media/view/media_view_overlay_widget.cpp` | `OUT OF SCOPE` | `OUT OF SCOPE` | `N/A` | By design ([DECISIONS.md](DECISIONS.md)): strictly `ashpd` XDG Desktop Portal open/save only |
| Media albums / grouped photo grid layout | `ui/grouped_layout.cpp` | `[ ]` | `[ ]` | `[ ]` | Currently renders each album item as a separate bubble |
| Interactive polls & quizzes (vote, retract, view results) | `history/view/media/history_view_poll.cpp` | `[ ]` | `[ ]` | `[ ]` | |
| In-app voice/audio playback bar | `media/player/` | `OUT OF SCOPE` | `OUT OF SCOPE` | `N/A` | By design ([DECISIONS.md](DECISIONS.md)): strictly `ashpd` XDG Desktop Portal external player |
| Forwarded-from header (`Forwarded from <origin>`) | `history_view_message.cpp` | `[x]` | `[x]` | `[x]` | Populated from TDLib `MessageForwardInfo::origin` |
| Channel post view count & "Comments (N)" footer button | `history_view_reply_button.cpp` | `[ ]` | `[ ]` | `[ ]` | |

---

## 5. Message Context Menu (`history_view_context_menu.cpp`)

| Action | `tdesktop` string | `tgrs-gpui` | `tgrs-xilem` | `tgrs-ratatui` |
| --- | --- | --- | --- | --- |
| Quick reactions bar | `reactions/` | `[x]` | `[~]` | `[~]` |
| Reply | `lng_context_reply_msg` | `[x]` | `[x]` | `[x]` |
| Quote and reply (selected fragment) | `lng_context_quote_and_reply` | `[x]` | `[ ]` | `[ ]` |
| Edit message / caption | `lng_context_edit_msg` | `[x]` | `[x]` | `[x]` |
| Pin / Unpin message | `lng_context_pin_msg` | `[x]` | `[x]` | `[x]` |
| Copy selected text / Copy text / Copy code | `lng_context_copy_text` / `lng_context_copy_selected` | `[x]` | `[x]` | `[x]` |
| Copy message link | `lng_context_copy_message_link` | `[x]` | `[x]` | `[x]` |
| Copy image / Save image / Save file | `lng_context_copy_image` / `lng_context_save_image` | `[~]` | `[~]` | `[~]` |
| Forward (single or selected, with search & "Hide sender name") | `lng_context_forward_msg` / `lng_context_forward_selected` | `[x]` | `[x]` | `[x]` |
| Select / Clear selection | `lng_context_select_msg` / `lng_context_clear_selection` | `[x]` | `[x]` | `[x]` |
| Delete (for me / for everyone) | `lng_context_delete_selected` | `[x]` | `[x]` | `[x]` |
| Report message | `lng_context_report_msg` | `[x]` | `[x]` | `[x]` |
| Translate message | `lng_context_translate` | `[ ]` | `[ ]` | `[ ]` |
| Show in folder (downloaded file) | `lng_context_show_in_folder` | `[ ]` | `[ ]` | `[ ]` |

---

## 6. Composer & Attachments (`history/view/controls/`)

| Feature / Component | `tdesktop` reference | `tgrs-gpui` | `tgrs-xilem` | `tgrs-ratatui` | Notes |
| --- | --- | --- | --- | --- | --- |
| Multiline text input (`Shift+Enter` newline, `Enter` send) | `history_view_compose_controls.cpp` | `[x]` | `[~]` | `[x]` | GPUI supports `Shift+Enter` newline + `Enter` send |
| `Up` arrow in empty composer edits last own message | `history_view_compose_controls.cpp` | `[x]` | `[x]` | `[ ]` | `Up` in empty composer (GPUI) / `↑ Edit last` button (Xilem) |
| Rich text formatting shortcuts (`Ctrl+B`, `Ctrl+I`, `Ctrl+Shift+X`, `Ctrl+Shift+M`, `Ctrl+Shift+P`) + TDLib `parseMarkdown` | `ui/widgets/fields/input_field.cpp` | `[x]` | `[~]` | `[~]` | TDLib `parseMarkdown` enabled for all 3 frontends; GPUI adds `Ctrl+B/I/Shift+X/M/P` wrap/unwrap shortcuts |
| Reply / Edit / Forward preview bar above composer | `history_view_forward_panel.cpp` | `[x]` | `[x]` | `[x]` | |
| Send silently toggle & right-click Send menu (Send without sound / Schedule message) | `chat_helpers/send_context_menu.cpp` | `[~]` | `[~]` | `[~]` | Silent toggle implemented; Schedule message missing |
| Attach files (XDG portal + Send as Photos vs Files prompt + caption) | `boxes/send_files_box.cpp` | `[x]` | `[x]` | `[x]` | Optional caption input wired in GPUI, Xilem, and Ratatui |
| Drag-and-drop files onto window | `history_view_drag.cpp` | `[x]` | `[ ]` | `[x]` | GPUI handles `ExternalPaths` drop directly into `SendAsPrompt` |
| Clipboard image/file paste (`Ctrl+V`) | `history_view_compose_controls.cpp` | `[x]` | `[~]` | `[x]` | GPUI falls back to `PasteAttachment` on non-text `Ctrl+V` |
| `@bot <query>` inline bot popup (visual grid + list) | `inline_bots/` | `[x]` | `[x]` | `[ ]` | |
| Autocomplete popups (`@mention`, `#hashtag`, `/command`, `:emoji`) | `chat_helpers/compose/` | `[ ]` | `[ ]` | `[ ]` | |
| Tabbed Emoji / Stickers / GIFs picker popover | `chat_helpers/tabbed_selector.cpp` | `[x]` | `[~]` | `[~]` | GPUI has tabbed Emoji / Stickers / GIFs popover |
| Cloud draft sync on chat switch | `history_view_compose_draft_writer.cpp` | `[x]` | `[x]` | `[x]` | |

---

## 7. Info Panel, Overlays & Settings (`info/`, `settings/sections/`)

| Screen / Drawer | `tdesktop` reference | `tgrs-gpui` | `tgrs-xilem` | `tgrs-ratatui` |
| --- | --- | --- | --- | --- |
| Chat / User Info panel (name, username, phone, bio, status, Mute/Pin/Archive quick actions) | `info/profile/` | `[x]` | `[x]` | `[x]` |
| Group / Channel Members list (avatars, online status, admin/owner badges) | `info/members/` | `[x]` | `[x]` | `[ ]` | |
| Shared Media browser (Photos, Videos, Files, Links, Music, Voice, GIFs) | `info/media/` | `[x]` | `[x]` | `[ ]` |
| Common groups list | `info/common_groups/` | `[ ]` | `[ ]` | `[ ]` |
| In-chat message search with click-to-jump | `history_view_compose_search.cpp` | `[x]` | `[x]` | `[x]` |
| Pinned messages drawer with click-to-jump | `history_view_pinned_section.cpp` | `[x]` | `[x]` | `[x]` |
| Edit Profile (first name, last name, bio, username) | `settings_information.cpp` | `[x]` | `[x]` | `[x]` |
| Active Sessions / Devices (list, terminate, terminate all) | `settings_active_sessions.cpp` | `[x]` | `[x]` | `[x]` |
| Local Storage & cache cleanup | `settings_local_storage.cpp` | `[x]` | `[x]` | `[x]` |
| Downloads manager (pause/resume/cancel/open) | `info/downloads/` | `[x]` | `[x]` | `[x]` |
| Blocked users list | `settings_blocked_peers.cpp` | `[x]` | `[x]` | `[x]` |
| Privacy & Security settings | `settings_privacy_security.cpp` | `[x]` | `[x]` | `[x]` |
| Notification settings (global scopes + per-chat) | `settings_notifications.cpp` | `[x]` | `[x]` | `[x]` |
| Create Group / Create Channel / New Secret Chat | `window_main_menu.cpp` | `[ ]` | `[ ]` | `[ ]` |
| Contacts list | `boxes/peers/edit_participants_box.cpp` | `[ ]` | `[ ]` | `[ ]` |

---

## 8. Official Keyboard Shortcuts (`core/shortcuts.cpp`)

| Shortcut | `tdesktop` command | `tgrs-gpui` | `tgrs-xilem` | `tgrs-ratatui` |
| --- | --- | --- | --- | --- |
| `Ctrl+C` | Copy highlighted text / selected messages | `[x]` | `[x]` | `[x]` |
| `Ctrl+F` | Search messages in current chat | `[x]` | `[ ]` | `[x]` |
| `Ctrl+K` / `Esc` | Focus chat search / dismiss popovers & selection | `[x]` | `[ ]` | `[x]` |
| `Alt+Up` / `Alt+Down` / `Ctrl+PgUp` / `Ctrl+PgDn` | Previous / Next chat | `[x]` | `[ ]` | `[x]` |
| `Ctrl+1..8` | Open pinned chat 1..8 | `[x]` | `[ ]` | `[ ]` |
| `Ctrl+0` | Open Saved Messages | `[x]` | `[ ]` | `[ ]` |
| `Ctrl+9` | Open Archive | `[x]` | `[ ]` | `[ ]` |
| `Ctrl+Shift+Up` / `Ctrl+Shift+Down` | Previous / Next folder | `[x]` | `[ ]` | `[x]` |
| `Ctrl+R` | Mark chat as read | `[x]` | `[ ]` | `[x]` |
| `Ctrl+Q` / `Ctrl+W` | Quit / Close | `[ ]` | `[ ]` | `[x]` |
| `Up` (empty composer) | Edit last outgoing message | `[x]` | `[x]` | `[ ]` |
