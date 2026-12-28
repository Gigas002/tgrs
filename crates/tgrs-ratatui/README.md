# tgrs-ratatui

The `tgrs-ratatui` binary: a terminal UI for Telegram over the shared services of
[tgrs-app](../tgrs-app/README.md), drawn with [tgrs-ratatui-ui](../tgrs-ratatui-ui/README.md).
Its library target holds the modules, so the integration tests reach them; `main.rs` only
parses the command line, resolves the settings and runs the app.

May depend on: `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-tdlib`, `tgrs-app`, `tgrs-ratatui-ui`; restricted
libraries: `clap`, `crossterm`, `image`, `ratatui`, `toml`, `tracing-subscriber`
([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `cli` | The command line (clap), turned into `settings::CliOverrides` |
| `config` | `keymap.toml` and `theme.toml` as read; `config.toml` comes from `tgrs-app` |
| `settings` | The resolved settings over `tgrs-app`'s, plus the keymap and the look: the theme and the layout |
| `logger` | The log file, through `tgrs-app`'s logger |
| `app` | The run loop: actions, events, the shared context, logging in, the keychain, media |
| `ui` | The loop's plumbing: the terminal, its events and the clock as ports, mouse input on lists, the component traits, the text input, image previews' cache |
| `screens` | The panes and popups, one folder each |
| `widgets` | Pieces of screens that know the domain: a message, a row of the chat, archive and topic lists |
| `editor` | Writing a message in an external editor |

The Cargo features and what each adds: [README.md](../README.md#build-features).
