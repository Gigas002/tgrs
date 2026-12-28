# Telegram Desktop (`tdesktop`) UI Design System & Layout Spec

This document is the shared visual specification derived from official `tdesktop`
(`Telegram/SourceFiles/` and `Telegram/Resources/`). It owns **design tokens, layout
geometry, component anatomy, and Penpot design-system sync** across all five frontends
(`tgrs-rune`, `tgrs-egui`, `tgrs-gpui`, `tgrs-xilem`, and `tgrs-ratatui` within terminal
constraints).

> **Feature & interaction parity status** (every `tdesktop` feature, shortcut, backend
> capability, and per-frontend gap) lives exclusively in
> [`docs/TELEGRAM_FEATURE_MATRIX.md`](TELEGRAM_FEATURE_MATRIX.md).

---

## 1. Shared Design System & Penpot Sync

- **Token source**: [`assets/tokens/telegram-night.json`](../assets/tokens/telegram-night.json)
  contains exact W3C DTCG color & dimension tokens extracted from `tdesktop`:
  - `Telegram/Resources/night.tdesktop-theme` (`colors.tdesktop-theme`)
  - `Telegram/SourceFiles/dialogs/dialogs.style` (`dialogsRowHeight = 62px`)
  - `Telegram/SourceFiles/ui/chat/chat.style` (`msgMaxWidth = 430px`, `msgMinWidth = 160px`,
    `msgPhotoSize = 33px`, `msgPadding = 11x8px`, `bubbleRadiusLarge = 16px`)
  - `Telegram/SourceFiles/info/info.style` (`topBarHeight = 54px`, `infoMinimalWidth = 324px`)
  - `Telegram/SourceFiles/window/window.style` (`columnMaximalWidthLeft = 540px`,
    `columnMinimalWidthMain = 380px`, `columnMinimalWidthThird = 292px`)
- **Penpot workflow**: Import `assets/tokens/telegram-night.json` directly into Penpot Tokens
  (or connect a Penpot MCP server in the agent environment) so all five `tgrs-*-ui` crates
  (`tgrs-rune-ui`, `tgrs-egui-ui`, `tgrs-gpui-ui`, `tgrs-xilem-ui`, `tgrs-ratatui-ui`) derive
  their palette, spacing, radii, and component anatomy from one shared specification.
- **Runtime customization**: All five frontends apply live-reloading user overrides from one
  `theme.toml` (`crates/tgrs-app/src/theme/`) covering `[palette]`, `[colors]`, `[sizes]`,
  `[fonts]`, `[controls]`, `[background]`, `[chat]`, `[panels]`, and `[buttons]`.
- **Zero bundled fonts**: All frontends use system fonts only via `fontique` and `[fonts]` in
  `theme.toml` (never bundled inside binaries; read receipts & reaction badges use SVGs in
  [`assets/icons/`](../assets/icons/)).

---

## 2. Shell Layout Geometry & `theme.toml` Panel Defaults

Reference geometry from `tdesktop/Telegram/SourceFiles/window/window.style`:

| Region | `tdesktop` Reference | Default Geometry | `theme.toml` Controls |
| --- | --- | --- | --- |
| **Folders Rail** | `window_filters_menu.cpp` (`sideBarBg = #0e1621`) | `68px` vertical left rail, `☰` main menu button + 6 folder slots + unread badges | `[panels.folders]` (`visible`, `side`, `size`, `order`) |
| **Chat List / Topics Sidebar** | `dialogs/dialogs.style` (`dialogsRowHeight = 62px`) | `62px` virtualized rows; forum view optionally shows compact avatar-only chat strip beside topics | `[panels.chats]` (`visible`, `side`, `size`, `order`, `topics_avatar_strip = true`) |
| **Chat Header** | `info/info.style` (`topBarHeight = 54px`) | `54px` bar: peer title/status/typing + configurable right action buttons (replaced by multi-select bar when selecting) | `[panels.header]` (`visible`, `side`, `right = [...]`) |
| **Pinned Message Strip** | `history/view/history_view_pinned_bar.cpp` | `44px` strip under chat header (click cycles pins; icon opens pinned drawer) | `[panels.pinned]` (`visible`, `side`) |
| **Composer Bar** | `history/view/controls/history_view_compose_controls.cpp` | Multiline input + Reply/Edit banner + left/right action buttons | `[panels.composer]` (`visible`, `side`, `left = [...]`, `right = [...]`) |
| **Info Panel / Modal Overlays** | `info/info_wrap_widget.cpp` (`columnMinimalWidthThird = 292px`, `infoMinimalWidth = 324px`) | Default `mode = "modal"`: Profile docks in 3rd column while Settings/Search/etc. open in centered dimmed modal; `mode = "panel"` docks all overlays in 3rd column | `[panels.info]` (`visible`, `side`, `size`, `order`, `mode = "modal" \| "panel"`) |
| **Status / Toasts** | `ui/toast/toast.h` | Default `style = "toast"` floating notification pill; `style = "bar"` renders a persistent status strip | `[panels.status]` (`visible`, `side`, `style = "toast" \| "bar"`) |

---

## 3. Component Visual Anatomy

- **Chat Row (`62px`)**: `46px` circular avatar (photo or deterministic peer-color initials + online status dot) | title + outgoing `✓`/`✓✓` + timestamp on top row | red `Draft:` or last-message preview + `@` mention badge + active/muted unread count pill on bottom row.
- **Message Bubble (`160px..430px`, `11×8px` padding, `16px` large radius)**:
  - Consecutive messages from the same sender within `[chat] group_window_secs` (default `600s`) tighten vertical spacing and use asymmetric grouped corner radii; the final bubble in a group carries a directional tail when `[chat] bubble_tails = true` and aligns with the `33px` incoming group avatar column.
  - Content stack: optional sender name (groups) → optional `Forwarded from` header → optional clickable reply quote bar → optional media thumbnail / bare borderless sticker / file row → formatted text runs (all 9 `TextStyle` flags) → optional `LinkCard` → inline `edited` + timestamp + read-receipt SVG (`check.svg` / `check_double.svg`) → clickable reaction pills.
- **Timeline Chrome**: Centered per-day date separator pills (`Today`, `Dec 15`), full-width `Unread messages` divider, floating bottom-right corner buttons (`@` unread mentions and `↓` scroll-to-bottom / `↩` reply-return), and bottom-of-channel `Sponsored` disclosure card when `sponsored-messages` is enabled.
- **Popovers & Context Menus**: Cursor-anchored popup menus with icon per item, danger styling for destructive actions (2-click armed confirm), inline quick-reaction bar for messages, right-click `Send` menu (`Send without sound`), and anchored tabbed Emoji / Stickers / GIFs picker popover (see [`TELEGRAM_FEATURE_MATRIX.md`](TELEGRAM_FEATURE_MATRIX.md) Part III for current `tgrs-xilem` & `tgrs-ratatui` layout differences).
