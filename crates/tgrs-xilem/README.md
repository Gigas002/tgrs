# tgrs-xilem

The Xilem GUI binary: a graphical Telegram client over the shared session of
[tgrs-app](../tgrs-app/README.md), drawn with [tgrs-xilem-ui](../tgrs-xilem-ui/README.md).
It reads the command line, turns clicks and typed text into the session's actions, and
draws the session's view models; backend calls go through `tgrs-client` and `tgrs-app` only.

May depend on: `tgrs-assets`, `tgrs-i18n`, `tgrs-client`, `tgrs-app`, `tgrs-xilem-ui`; restricted
libraries: `clap`, `image`, `imaging_vello_gpu`, `masonry`, `masonry_winit`, `tracing-subscriber`, `xilem`
([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `cli` | The `clap` arguments |
| `emoji` | Draws the signs of fonts that hold pictures, on the way to `vello_gpu` |
| `bridge` | The backend task over `tgrs_app::bridge`, and decoding pictures off the UI thread |
| `state` | `AppState`: the shared session plus Xilem's own state (theme, decoded pictures, animation frame, where to scroll) |
| `theme` | What the theme makes of the design system, Masonry's widgets and the fonts, again when it is saved |
| `screens` | The screens: sign-in, the workspace, the sidebar, the chat pane, the side panel |
