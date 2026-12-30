# tgrs-gpui

The GPUI GUI binary: a graphical Telegram client over the shared session of
[tgrs-app](../tgrs-app/README.md), drawn with [tgrs-gpui-ui](../tgrs-gpui-ui/README.md). It
reads the command line, turns key bindings, clicks and typed text into the session's
actions, and draws the session's view models; backend calls go through `tgrs-client` and `tgrs-app` only.

May depend on: `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-client`, `tgrs-app`, `tgrs-gpui-ui`; restricted
libraries: `clap`, `gpui`, `gpui-component`, `gpui_platform`, `tracing-subscriber`
([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `cli` | The `clap` arguments |
| `app` | `TelegramApp`: key bindings, dispatching actions, applying effects; keeps only GPUI's own state (focus, text boxes, list scroll, the mouse text selection, the open menu, decoded images) |
| `design` | Fills the design system in with the theme and the system's fonts, again when the theme is saved |
| `screens` | The screens, one module each, each drawing one view model |
