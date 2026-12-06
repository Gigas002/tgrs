# tgrs

The `tgrs` binary: a terminal UI for Telegram over [libtgrs](../libtgrs/README.md). Its
library target holds the modules, so the integration tests reach them; `main.rs` only
parses the command line, resolves the settings and runs the app.

May depend on: `libtgrs`, `tgrs-tui-ui`; restricted libraries: `clap`, `crossterm`,
`image`, `ratatui`, `toml`, `tracing-subscriber` ([docs/CRATES.md](../docs/CRATES.md)).

| Module | What |
| ------ | ---- |
| `cli` | The command line (clap), turned into `settings::CliOverrides` |
| `config` | `config.toml`, `keymap.toml` and `theme.toml` as read |
| `settings` | The resolved settings: command line over files over defaults; the keymap and the theme |
| `logger` | The log file |
| `app` | The run loop: actions, the shared context, logging in, media |
| `ui` | The loop's plumbing: the terminal, its events and the clock as ports, mouse input on lists, the component traits, the text input, image previews' cache |
| `screens` | The panes and popups, one folder each |
| `widgets` | Pieces of screens that know the domain: a message, a row of the chat, archive and topic lists |
| `credentials` | The database key in the system keychain (`keychain` feature) |
| `attachment` | Files attached to the prompt: dropped paths, the clipboard's files and images |
| `editor` | Writing a message in an external editor |
| `file_chooser` | The desktop's file dialog (`file-chooser` feature) |
| `media`, `photo` | Opening and saving files; images to send as photos (`jxl` feature) |
| `notifier` | Desktop notifications (`notifications` feature) |
| `utils` | The XDG directories |

The Cargo features and what each adds: [README.md](../README.md#build-features).
