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
        tgrs_egui[tgrs-egui]
        tgrs_rune[tgrs-rune]
    end
    subgraph l1 [Design systems: no domain logic]
        tgrs_ratatui_ui[tgrs-ratatui-ui]
        tgrs_xilem_ui[tgrs-xilem-ui]
        tgrs_gpui_ui[tgrs-gpui-ui]
        tgrs_egui_ui[tgrs-egui-ui]
        tgrs_rune_ui[tgrs-rune-ui]
    end
    subgraph l2 [Shared application and desktop services]
        tgrs_app[tgrs-app]
    end
    subgraph l25 [Backend facade: feature- and config-selected Telegram client]
        tgrs_client[tgrs-client]
    end
    subgraph l3 [Backend adapters: protocol implementations]
        tgrs_tdlib[tgrs-tdlib]
        tgrs_engine[tgrs-engine]
    end
    subgraph l35 [Platform: what each system does for tgrs, behind the same functions]
        tgrs_linux[tgrs-linux]
        tgrs_windows[tgrs-windows]
    end
    subgraph l4 [Domain: pure types, rules, neutral store, and message cache]
        tgrs_core[tgrs-core]
    end
    subgraph l5 [Resources: what the binaries have built in]
        tgrs_assets[tgrs-assets]
        tgrs_i18n[tgrs-i18n]
    end

    tgrs_core --> tgrs_i18n
    tgrs_app --> tgrs_assets
    tgrs_ratatui --> tgrs_assets
    tgrs_xilem --> tgrs_assets
    tgrs_gpui --> tgrs_assets
    tgrs_egui --> tgrs_assets
    tgrs_rune --> tgrs_assets
    tgrs_tdlib --> tgrs_i18n
    tgrs_engine --> tgrs_i18n
    tgrs_client --> tgrs_i18n
    tgrs_app --> tgrs_i18n
    tgrs_ratatui --> tgrs_i18n
    tgrs_xilem --> tgrs_i18n
    tgrs_gpui --> tgrs_i18n
    tgrs_egui --> tgrs_i18n
    tgrs_rune --> tgrs_i18n
    tgrs_tdlib --> tgrs_core
    tgrs_engine --> tgrs_core
    tgrs_client --> tgrs_core
    tgrs_client --> tgrs_tdlib
    tgrs_client --> tgrs_engine
    tgrs_app --> tgrs_core
    tgrs_app --> tgrs_client
    tgrs_linux --> tgrs_i18n
    tgrs_app --> tgrs_linux
    tgrs_app --> tgrs_windows
    tgrs_ratatui --> tgrs_core
    tgrs_ratatui --> tgrs_client
    tgrs_ratatui --> tgrs_app
    tgrs_ratatui --> tgrs_ratatui_ui
    tgrs_xilem --> tgrs_client
    tgrs_xilem --> tgrs_app
    tgrs_xilem --> tgrs_xilem_ui
    tgrs_gpui --> tgrs_core
    tgrs_gpui --> tgrs_client
    tgrs_gpui --> tgrs_app
    tgrs_gpui --> tgrs_gpui_ui
    tgrs_egui --> tgrs_core
    tgrs_egui --> tgrs_client
    tgrs_egui --> tgrs_app
    tgrs_egui --> tgrs_egui_ui
    tgrs_rune --> tgrs_core
    tgrs_rune --> tgrs_client
    tgrs_rune --> tgrs_app
    tgrs_rune --> tgrs_rune_ui
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `tgrs-assets` |  |  | `serde_json` |
| `tgrs-i18n` |  |  | `fluent-bundle` |
| `tgrs-core` | `tgrs-i18n` |  |  |
| `tgrs-tdlib` | `tgrs-i18n`, `tgrs-core` |  | `serde_json`, `tdlib-rs` |
| `tgrs-engine` | `tgrs-i18n`, `tgrs-core` |  | `grammers-client`, `grammers-crypto`, `grammers-mtsender`, `grammers-session`, `grammers-tl-types`, `rusqlite`, `serde_json`, `turso` |
| `tgrs-client` | `tgrs-i18n`, `tgrs-core`, `tgrs-tdlib`, `tgrs-engine` |  |  |
| `tgrs-linux` | `tgrs-i18n` |  | `ashpd`, `wl-clipboard-rs` |
| `tgrs-windows` |  |  | `clipboard-win`, `image`, `open`, `rfd`, `rusqlite` |
| `tgrs-app` | `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-client`, `tgrs-linux`, `tgrs-windows` |  | `image`, `serde_json`, `toml`, `tracing-subscriber` |
| `tgrs-ratatui-ui` |  |  | `image`, `ratatui`, `ratatui-explorer`, `ratatui-image` |
| `tgrs-xilem-ui` |  |  | `image`, `masonry`, `xilem` |
| `tgrs-gpui-ui` |  |  | `gpui`, `gpui-component` |
| `tgrs-egui-ui` |  |  | `egui`, `egui_extras`, `image` |
| `tgrs-rune-ui` |  |  | `rune` |
| `tgrs-ratatui` | `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-client`, `tgrs-app`, `tgrs-ratatui-ui` |  | `clap`, `crossterm`, `image`, `ratatui`, `toml` |
| `tgrs-xilem` | `tgrs-assets`, `tgrs-i18n`, `tgrs-client`, `tgrs-app`, `tgrs-xilem-ui` |  | `clap`, `image`, `imaging_vello_gpu`, `masonry`, `masonry_winit`, `tracing-subscriber`, `xilem` |
| `tgrs-gpui` | `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-client`, `tgrs-app`, `tgrs-gpui-ui` |  | `clap`, `gpui`, `gpui-component`, `gpui_platform`, `tracing-subscriber` |
| `tgrs-egui` | `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-client`, `tgrs-app`, `tgrs-egui-ui` | `egui_kittest` | `clap`, `eframe`, `egui`, `winit` |
| `tgrs-rune` | `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-client`, `tgrs-app`, `tgrs-rune-ui` |  | `clap`, `rune` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use; **Tests also use**: the workspace
  crates and restricted libraries its tests may add (`[dev-dependencies]`: a live test
  driving a compositor or a bus). Anything else is an error.
- **Restricted dependencies** are the libraries that decide a terminal, a toolkit, a
  display protocol, a command line, a file format or a backend. Each may appear only in the
  crates that list it; every other library is free to use by the rules of ARCHITECTURE.md
  §10. The restricted libraries:
  <!-- restricted:begin -->
  `ashpd`, `clap`, `clipboard-win`, `crossterm`, `dirs`, `eframe`, `egui`, `egui_extras`, `egui_kittest`, `fluent-bundle`, `gpui`, `gpui-component`, `gpui_platform`, `grammers-client`, `grammers-crypto`, `grammers-mtsender`, `grammers-session`, `grammers-tl-types`, `image`, `imaging_vello_gpu`, `masonry`, `masonry_winit`, `open`, `ratatui`, `ratatui-explorer`, `ratatui-image`, `rfd`, `rune`, `rusqlite`, `serde_json`, `tdlib-rs`, `toml`, `tracing-subscriber`, `turso`, `winit`, `wl-clipboard-rs`, `xilem`
  <!-- restricted:end -->
- A table lists what is **allowed**, not what is used: an edge can be added here before
  its first use.

## Who owns what

| Crate | Layer | Owns | Never |
| ----- | ----- | ---- | ----- |
| `tgrs-assets` | Resources | The shared icons (`Icon`) and design tokens (`Tokens`), embedded from the repository's [assets/](../assets/), and the system's fonts (`fonts`) | a toolkit's types |
| `tgrs-i18n` | Resources | Every text a user reads: `t!("key")` and the Fluent files embedded from [assets/locales/](../assets/locales/) | deciding which text to show |
| `tgrs-core` | Domain | Pure domain model (`model/`), rules, formatters, client contracts (`client/`), backend-neutral in-memory `store/`, and open-chat message cache (`open_chat/`) | IO, TDLib, rendering, config |
| `tgrs-tdlib` | Backend adapter | Conversion layer (`convert/`) wrapping `tdlib-rs` and TDLib async `client/` populating `tgrs_core::store::Store` | leaking `tdlib-rs` types outside the crate, rendering, CLI, config |
| `tgrs-engine` | Backend adapter | Native Rust Telegram engine (`db/` on `rusqlite`/optional `turso`, keychain auth-key crypto, flood-wait `scheduler/`, `files/`, `updates/`, `transport/`, `replay/`) populating `tgrs_core::store::Store` | touching TDLib's database, secret chats, rendering, CLI, config |
| `tgrs-client` | Backend facade | Unified `Client`, `Requests`, `Files`, `Store`, and `capabilities()`, selecting compiled Telegram backends by Cargo feature (`tdlib`, `grammers`) and config | leaking backend-specific types, rendering, CLI, config |
| `tgrs-linux` | Platform (Linux) | The clipboard of Wayland, the file dialog of the XDG portal and its opening of files and links, which files are programs, the XDG directories, notifications over D-Bus; empty on Windows | workspace crates other than the texts; deciding what tgrs does with any of it |
| `tgrs-windows` | Platform (Windows) | The clipboard, the file dialog, opening files and links, directories, notifications and the rules for file names on Windows; empty on other systems | workspace crates; deciding what tgrs does with any of it |
| `tgrs-app` | Application and desktop services | Shared view-models (`session`: screen state, actions, `update`), every request to Telegram and its answer (`bridge`: sign-in, the database's key, the ordered queues, the offline demo), shared config (`config.toml`, `theme.toml`), resolved settings, logger, keychain credentials, the desktop services over the crate of the system (`media`, `file_chooser`, `notifier`, `utils`), JXL photo conversion, attachment helpers | terminal or GUI rendering, `clap` CLI parsing |
| `tgrs-ratatui-ui` | Design system (Ratatui) | The terminal's look: `tokens/`, `atoms/`, `molecules/`, from plain values; image previews and the file explorer widget | domain types; it never depends on a workspace crate |
| `tgrs-xilem-ui` | Design system (Xilem) | The Xilem GUI's look: `tokens/` (filled in by the frontend from the shared design tokens), `atoms/`, `molecules/`, `icons/` (draws the SVGs it is given) on Xilem/Masonry, from plain values | domain types; it never depends on a workspace crate |
| `tgrs-gpui-ui` | Design system (GPUI) | The GPUI GUI's look: `tokens/` (filled in by the frontend from the shared design tokens), `icons/` (serves the SVGs it is given), `atoms/`, `molecules/` on GPUI and gpui-component, which gets its theme here, from plain values | domain types; it never depends on a workspace crate |
| `tgrs-egui-ui` | Design system (egui) | The egui GUI's look: `tokens/` (filled in by the frontend from the shared design tokens, and egui's style and fonts made of them), `icons/` (draws the SVGs it is given), `atoms/`, `molecules/` on egui, from plain values | domain types; it never depends on a workspace crate |
| `tgrs-rune-ui` | Design system (Rune) | The Rune GUI's look: `tokens/` (filled in by the frontend from the shared design tokens), `icons/` (draws the SVGs it is given), `atoms/`, `molecules/` on Rune, from plain values | domain types; it never depends on a workspace crate |
| `tgrs-ratatui` | Frontend (Ratatui TUI) | The Ratatui TUI binary: cli, keymap, TUI theme adapter, external `$EDITOR`, app loop, screens (state, view model, view) and widgets | TDLib calls outside `tgrs-tdlib` |
| `tgrs-xilem` | Frontend (Xilem GUI) | The Xilem GUI binary: cli, bridge, screens, widgets | TDLib calls outside `tgrs-tdlib` |
| `tgrs-gpui` | Frontend (GPUI GUI) | The GPUI binary: cli, key bindings, screens drawing the shared session | TDLib calls outside `tgrs-tdlib` |
| `tgrs-egui` | Frontend (egui GUI) | The egui binary: cli, keys, screens drawing the shared session | TDLib calls outside `tgrs-tdlib` |
| `tgrs-rune` | Frontend (Rune GUI) | The Rune binary: cli, keys, screens drawing the shared session | TDLib calls outside `tgrs-tdlib` |

**Headless first**: everything tgrs does runs without a UI, so every frontend and the
tests share it and behave the same; a frontend only reads input and draws.
