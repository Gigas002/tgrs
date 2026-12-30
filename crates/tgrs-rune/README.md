# tgrs-rune

The Rune GUI binary: a graphical Telegram client over the shared session of
[tgrs-app](../tgrs-app/README.md), drawn with [tgrs-rune-ui](../tgrs-rune-ui/README.md) on
[Rune](https://github.com/anomalyco/rune). It reads the command line, turns clicks, keys and
typed text into the session's actions, and draws the session's view models; backend calls go
through `tgrs-client` and `tgrs-app` only.

May depend on: `tgrs-assets`, `tgrs-i18n`, `tgrs-core`, `tgrs-client`, `tgrs-app`, `tgrs-rune-ui`; restricted
libraries: `clap`, `rune` ([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `cli` | The `clap` arguments |
| `app` | `TelegramApp`: the shared session plus Rune's own state (text editors, scroll position, loaded pictures); runs actions, applies their effects |
| `design` | Fills the design system in with the theme and its fonts |
| `keys` | The session's shortcuts and the composer's keys, taken before Rune's own |
| `screens` | The screens: sign-in, the sidebar, the chat, the composer, the drawer, the menus |
