# The crates

Every crate of tgrs, what it may depend on and what it owns. **This structure is a
rule**: a change to it needs a reason, the user's agreement, and lands here first. The
template's `scripts/check_crates.py` (the `crates` gate) checks every manifest against the
table and the diagram below. The layers and why they exist are in
[ARCHITECTURE.md](../docs/ARCHITECTURE.md) §1 and §14; how they map onto this repository,
its §0.

Each crate sits in `crates/<name>/`.

## The graph

Arrows point from a crate to what it may depend on. Dependencies point down only.

```mermaid
flowchart TD
    subgraph l0 [Frontends: binaries]
        tgrs_ratatui[tgrs-ratatui]
        tgrs_xilem[tgrs-xilem]
        tgrs_gpui[tgrs-gpui]
    end
    subgraph l1 [Design systems: no domain logic]
        tgrs_ratatui_ui[tgrs-ratatui-ui]
        tgrs_xilem_ui[tgrs-xilem-ui]
    end
    subgraph l2 [Shared application and desktop services]
        tgrs_app[tgrs-app]
    end
    subgraph l3 [Domain and use cases]
        libtgrs[libtgrs]
    end

    tgrs_app --> libtgrs
    tgrs_ratatui --> libtgrs
    tgrs_ratatui --> tgrs_app
    tgrs_ratatui --> tgrs_ratatui_ui
    tgrs_xilem --> libtgrs
    tgrs_xilem --> tgrs_app
    tgrs_xilem --> tgrs_xilem_ui
    tgrs_gpui --> libtgrs
    tgrs_gpui --> tgrs_app
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `libtgrs` |  |  | `serde_json`, `tdlib-rs` |
| `tgrs-app` | `libtgrs` |  | `image`, `toml`, `tracing-subscriber` |
| `tgrs-ratatui-ui` |  |  | `image`, `ratatui`, `ratatui-explorer`, `ratatui-image` |
| `tgrs-xilem-ui` |  |  | `image`, `masonry`, `xilem` |
| `tgrs-ratatui` | `libtgrs`, `tgrs-app`, `tgrs-ratatui-ui` |  | `clap`, `crossterm`, `image`, `ratatui`, `toml`, `tracing-subscriber` |
| `tgrs-xilem` | `libtgrs`, `tgrs-app`, `tgrs-xilem-ui` |  | `clap`, `image`, `masonry`, `tracing-subscriber`, `xilem` |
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
| `libtgrs` | Domain and use cases | The Telegram client on TDLib (`client/`), the store shared with the UI, the UI-agnostic model (pending split into `tgrs-core` and `tgrs-tdlib`) | the terminal, rendering |
| `tgrs-app` | Application and desktop services | Shared config (`config.toml`, `theme.toml`), resolved settings, XDG paths, logger, keychain credentials, XDG portals (`media`, `file_chooser`), desktop notifications, JXL photo conversion, attachment helpers | terminal or GUI rendering, `clap` CLI parsing |
| `tgrs-ratatui-ui` | Design system (Ratatui) | The terminal's look: `tokens/`, `atoms/`, `molecules/`, from plain values; image previews and the file explorer widget | domain types; it never depends on a workspace crate |
| `tgrs-xilem-ui` | Design system (Xilem) | The Xilem GUI's look: `tokens/`, `atoms/`, `molecules/`, `icons/` on Xilem/Masonry, from plain values | domain types; it never depends on a workspace crate |
| `tgrs-ratatui` | Frontend (Ratatui TUI) | The Ratatui TUI binary: cli, keymap, TUI theme adapter, external `$EDITOR`, app loop, screens (state, view model, view) and widgets | TDLib calls outside the backend layer |
| `tgrs-xilem` | Frontend (Xilem GUI) | The Xilem GUI binary: cli, bridge, screens, widgets | TDLib calls outside the backend layer |
| `tgrs-gpui` | Frontend (GPUI GUI) | The GPUI binary: cli, bridge, screens, widgets | TDLib calls outside the backend layer |

**Headless first**: everything tgrs does runs without a UI, so every frontend and the
tests share it and behave the same; a frontend only reads input and draws.
