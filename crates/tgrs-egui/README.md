# tgrs-egui

The egui GUI binary: a graphical Telegram client over the shared session of
[tgrs-app](../tgrs-app/README.md), drawn with [tgrs-egui-ui](../tgrs-egui-ui/README.md).
It reads the command line, turns clicks, keys and typed text into the session's actions, and
draws the session's view models; TDLib calls go through `tgrs-tdlib` only.

May depend on: `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-tdlib`, `tgrs-app`, `tgrs-egui-ui`; restricted
libraries: `clap`, `eframe`, `egui`, `winit`, in tests `egui_kittest`
([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `cli` | The `clap` arguments |
| `app` | `TelegramApp`: the shared session plus egui's own state (scroll position, open menu, loaded pictures); runs actions, applies their effects |
| `keys` | The session's shortcuts and the composer's keys, taken out of the input before egui sees it |
| `screens` | The screens: sign-in, the sidebar, the chat, the composer, the drawer, the menus |
