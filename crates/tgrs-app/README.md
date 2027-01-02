# tgrs-app

The application and desktop services every tgrs frontend shares: the settings and
`config.toml`, the logger, the shared view-models (`session`) every frontend draws from, the backend every frontend asks Telegram through, and the desktop
(keychain, file dialog, notifications, media), whose services are in the crate of the system. It parses no command line and draws nothing;
the frontends (`tgrs-ratatui`, `tgrs-xilem`, `tgrs-gpui`, `tgrs-rune`)
do.

May depend on: `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-tdesktop-theme`, `tgrs-lottie`, `tgrs-client`, and `tgrs-linux` or, on Windows, `tgrs-windows`; restricted libraries: `image`, `serde_json`, `toml`,
`tracing-subscriber` ([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `config` | Finding, reading and deserializing `config.toml` |
| `settings` | The settings: command-line overrides > `config.toml` > built-in defaults |
| `logger` | The `tracing` subscriber: a rotated file log, plus stderr when asked |
| `session` | The shared view-models every frontend draws from: state, `Action`, `update` → `Effects` (backend commands, scroll, text boxes) for sign-in, the chat list, the timeline, the composer, overlays and media |
| `bridge` | Everything asked of Telegram, for every frontend: signing in, the encrypted database's key, the backend that runs commands in ordered queues and reports events, and the offline demo |
| `credentials` | The encrypted database's key, in the system keychain (feature `keychain`) |
| `file_chooser` | Picking files to send in the system's file dialog (feature `file-chooser`) |
| `media` | Opening media in the default application and saving it to the download directory |
| `notifier` | Desktop notifications for new messages (feature `notifications`) |
| `player` | What moves by itself, stickers and GIFs: each frame at the size it is shown in, when it is due (feature `playback`) |
| `presence` | What comes and goes by and by, for the GUIs whose toolkit moves nothing by itself |
| `qr` | Links as QR codes, for every screen that shows one: a bitmap, SVG, or lines of a terminal |
| `photo` | Images Telegram doesn't take as photos, converted first: JPEG XL to JPEG (feature `jxl`) |
| `attachment` | Files attached to the prompt: dropped paths, or an image pasted from the clipboard |
| `utils` | tgrs's directories and small path helpers |
