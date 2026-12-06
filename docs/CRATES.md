# The crates

Every crate of tgrs, what it may depend on and what it owns. **This structure is a
rule**: a change to it needs a reason, the user's agreement, and lands here first. The
template's `scripts/check_crates.py` (the `crates` gate) checks every manifest against the
table and the diagram below. The layers and why they exist are in
[ARCHITECTURE.md](ARCHITECTURE.md) §1 and §14; what the code doesn't follow yet is in its
§0, "Migration pending".

The crates sit at the repository root, each in the folder of its name (planned ones
included), not in `crates/`.

## The graph

Arrows point from a crate to what it may depend on. Dependencies point down only.

```mermaid
flowchart TD
    subgraph l0 [Frontends: binaries]
        tgrs[tgrs]
    end
    subgraph l1 [Design system: no domain logic]
        tgrs_tui_ui[tgrs-tui-ui: planned]
    end
    subgraph l2 [Domain and use cases]
        libtgrs[libtgrs]
    end

    tgrs --> libtgrs
    tgrs --> tgrs_tui_ui
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `libtgrs` |  |  | `serde_json`, `tdlib-rs` |
| `tgrs-tui-ui` |  |  | `ratatui`, `ratatui-explorer`, `ratatui-image` |
| `tgrs` | `libtgrs`, `tgrs-tui-ui` |  | `clap`, `crossterm`, `image`, `ratatui`, `toml`, `tracing-subscriber` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use; **Tests also use**: the workspace
  crates and restricted libraries its tests may add (`[dev-dependencies]`: a live test
  driving a compositor or a bus). Anything else is an error.
- **Restricted dependencies** are the libraries that decide a terminal, a toolkit, a
  display protocol, a command line, a file format or a backend. Each may appear only in the
  crates that list it; every other library is free to use by the rules of ARCHITECTURE.md
  §10. The restricted libraries:
  <!-- restricted:begin -->
  `clap`, `crossterm`, `dirs`, `image`, `ratatui`, `ratatui-explorer`, `ratatui-image`, `serde_json`, `tdlib-rs`, `toml`, `tracing-subscriber`
  <!-- restricted:end -->
- A table lists what is **allowed**, not what is used: an edge can be added here before
  its first use.

## Who owns what

| Crate | Layer | Owns | Never |
| ----- | ----- | ---- | ----- |
| `libtgrs` | Domain and use cases | The Telegram client on TDLib (`client/`), the store shared with the UI, the UI-agnostic model | the terminal, rendering |
| `tgrs-tui-ui` (planned) | Design system | The terminal's look: `tokens/` (the theme), `atoms/`, `molecules/`, from plain values; image previews and the file explorer widget | domain types; it never depends on a workspace crate |
| `tgrs` | Frontend | The binary: cli, config, settings, logger, app, desktop integrations (credentials, editor, file chooser, media, notifier, photo), screens (state, view model, view) and widgets | TDLib calls outside libtgrs |

**Headless first**: everything tgrs does runs without a UI, so every frontend and the
tests share it and behave the same; a frontend only reads input and draws.
