# The crates

Every crate of tgrs, what it may depend on and what it owns. **This structure is a
rule**: a change to it needs a reason, the user's agreement, and lands here first. The
template's `scripts/check_crates.py` (the `crates` gate) checks every manifest against the
table and the diagram below. The layers and why they exist are in
[ARCHITECTURE.md](ARCHITECTURE.md) §1 and §14; how they map onto this repository, its §0.

The crates sit at the repository root, each in the folder of its name, not in
`crates/`.

## The graph

Arrows point from a crate to what it may depend on. Dependencies point down only.

```mermaid
flowchart TD
    subgraph l0 [Frontends: binaries]
        tgrs[tgrs]
        tgrs_gui[tgrs-gui]
        tgrs_gpui[tgrs-gpui]
    end
    subgraph l1 [Design systems: no domain logic]
        tgrs_tui_ui[tgrs-tui-ui]
        tgrs_gui_ui[tgrs-gui-ui]
    end
    subgraph l2 [Shared application and desktop services]
        tgrs_app[tgrs-app]
    end
    subgraph l3 [Domain and use cases]
        libtgrs[libtgrs]
    end

    tgrs_app --> libtgrs
    tgrs --> libtgrs
    tgrs --> tgrs_app
    tgrs --> tgrs_tui_ui
    tgrs_gui --> libtgrs
    tgrs_gui --> tgrs_app
    tgrs_gui --> tgrs_gui_ui
    tgrs_gpui --> libtgrs
    tgrs_gpui --> tgrs_app
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `libtgrs` |  |  | `serde_json`, `tdlib-rs` |
| `tgrs-app` | `libtgrs` |  | `image`, `toml`, `tracing-subscriber` |
| `tgrs-tui-ui` |  |  | `image`, `ratatui`, `ratatui-explorer`, `ratatui-image` |
| `tgrs-gui-ui` |  |  | `image`, `masonry`, `xilem` |
| `tgrs` | `libtgrs`, `tgrs-app`, `tgrs-tui-ui` |  | `clap`, `crossterm`, `image`, `ratatui`, `toml`, `tracing-subscriber` |
| `tgrs-gui` | `libtgrs`, `tgrs-app`, `tgrs-gui-ui` |  | `clap`, `image`, `masonry`, `tracing-subscriber`, `xilem` |
| `tgrs-gpui` | `libtgrs`, `tgrs-app` |  | `clap`, `gpui`, `gpui_platform`, `image`, `tracing-subscriber` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use; **Tests also use**: the workspace
  crates and restricted libraries its tests may add (`[dev-dependencies]`: a live test
  driving a compositor or a bus). Anything else is an error.
- **Restricted dependencies** are the libraries that decide a terminal, a toolkit, a
  display protocol, a command line, a file format or a backend. Each may appear only in the
  crates that list it; every other library is free to use by the rules of ARCHITECTURE.md
  §10. The restricted libraries:
  <!-- restricted:begin -->
  `clap`, `crossterm`, `dirs`, `gpui`, `gpui_platform`, `image`, `masonry`, `ratatui`, `ratatui-explorer`, `ratatui-image`, `serde_json`, `tdlib-rs`, `toml`, `tracing-subscriber`, `xilem`
  <!-- restricted:end -->
- A table lists what is **allowed**, not what is used: an edge can be added here before
  its first use.

## Who owns what

| Crate | Layer | Owns | Never |
| ----- | ----- | ---- | ----- |
| `libtgrs` | Domain and use cases | The Telegram client on TDLib (`client/`), the store shared with the UI, the UI-agnostic model | the terminal, rendering |
| `tgrs-app` | Application and desktop services | Shared config (`config.toml`, `theme.toml`), resolved settings (`[app]`, `[tui]`, `[gui]`, `[telegram]`, `[notifications]`, `[media]`, `[privacy]`, `[logger]`), XDG paths, logger, keychain credentials, XDG portals (`media`, `file_chooser`), desktop notifications, JXL photo conversion, attachment helpers | terminal or GUI rendering, `clap` CLI parsing |
| `tgrs-tui-ui` | Design system | The terminal's look: `tokens/` (the theme), `atoms/`, `molecules/`, from plain values; image previews and the file explorer widget | domain types; it never depends on a workspace crate |
| `tgrs-gui-ui` | Design system | The GUI's look: `tokens/` (palette, spacing, typography), `atoms/`, `molecules/` on Xilem/Masonry, from plain values | domain types; it never depends on a workspace crate |
| `tgrs` | Frontend (TUI) | The TUI binary: cli, keymap, TUI theme adapter, external `$EDITOR`, app loop, screens (state, view model, view) and widgets | TDLib calls outside libtgrs |
| `tgrs-gui` | Frontend (GUI) | The Xilem GUI binary: cli, Tokio-to-Xilem bridge, GUI screens (auth, chat, composer, overlays/drawers with TUI feature parity) | TDLib calls outside libtgrs |
| `tgrs-gpui` | Frontend (GUI) | The GPUI binary: cli, Tokio-to-GPUI bridge, Telegram Desktop-style UI (floating cursor context menus, virtualized sidebar & bottom-anchored timeline, drag multi-select, floating stickers popover, `@` inline bots, TUI parity overlays) | TDLib calls outside libtgrs |

**Headless first**: everything tgrs does runs without a UI, so every frontend and the
tests share it and behave the same; a frontend only reads input and draws.
