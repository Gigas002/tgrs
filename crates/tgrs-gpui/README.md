# tgrs-gpui

The GPUI GUI binary: a graphical Telegram client over the shared session of
[tgrs-app](../tgrs-app/README.md), drawn with [tgrs-gpui-ui](../tgrs-gpui-ui/README.md). It
reads the command line, keeps the GUI's state and renders it; TDLib calls go through
`tgrs-tdlib` only.

May depend on: `tgrs-core`, `tgrs-tdlib`, `tgrs-app`, `tgrs-gpui-ui`; restricted
libraries: `clap`, `gpui`, `gpui_platform`, `image`, `tracing-subscriber`
([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `cli` | The `clap` arguments |
| `app` | The `TelegramApp` entity: key bindings, focus, and what renders where |
| `state` | GPUI's own view state (context menus, overlays, inline queries, stickers, timeline rows) and the shared session types |
| `screens` | The screens, one module each |
