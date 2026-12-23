# tgrs-app

The application and desktop services every tgrs frontend shares: the settings and
`config.toml`, the logger, the shared view-models (`session`) every frontend draws from, the backend every frontend asks Telegram through, and the desktop
(keychain, portals, notifications, media). It parses no command line and draws nothing;
the frontends (`tgrs-ratatui`, `tgrs-xilem`, `tgrs-gpui`, `tgrs-egui`, `tgrs-rune`)
do.

May depend on: `tgrs-i18n`, `tgrs-core`, `tgrs-tdlib`; restricted libraries: `image`, `serde_json`, `toml`,
`tracing-subscriber` ([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `assets` | The icons and design tokens of the repository's `assets/`, embedded: `Icon` (SVG and terminal glyph), `Tokens` (colours and sizes) |
| `config` | Finding, reading and deserializing `config.toml` |
| `settings` | The settings: command-line overrides > `config.toml` > built-in defaults |
| `logger` | The `tracing` subscriber: a rotated file log, plus stderr when asked |
| `session` | The shared view-models every frontend draws from: state, `Action`, `update` → `Effects` (backend commands, scroll, text boxes) for sign-in, the chat list, the timeline, the composer, overlays and media |
| `bridge` | Everything asked of Telegram, for every frontend: signing in, the encrypted database's key, the backend that runs commands in ordered queues and reports events, and the offline demo |
| `credentials` | The encrypted TDLib database's key, in the system keychain (feature `keychain`) |
| `fonts` | The system's fonts, for toolkits that don't know generic families (feature `fonts`) |
| `file_chooser` | Picking files to send through the XDG desktop portal (feature `file-chooser`) |
| `media` | Opening media in the default application and saving it to the download directory |
| `notifier` | Desktop notifications for new messages (feature `notifications`) |
| `photo` | Images Telegram doesn't take as photos, converted first: JPEG XL to JPEG (feature `jxl`) |
| `attachment` | Files attached to the prompt: dropped paths, or an image pasted from the clipboard |
| `utils` | XDG base directories and small path helpers |
