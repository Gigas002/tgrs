# tgrs-xilem

The Xilem GUI binary: a graphical Telegram client over the shared session of
[tgrs-app](../tgrs-app/README.md), drawn with [tgrs-xilem-ui](../tgrs-xilem-ui/README.md).
It reads the command line, keeps the GUI's state and turns it into views; TDLib calls go
through `tgrs-tdlib` only.

May depend on: `tgrs-core`, `tgrs-tdlib`, `tgrs-app`, `tgrs-xilem-ui`; restricted
libraries: `clap`, `image`, `masonry`, `tracing-subscriber`, `xilem`
([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `cli` | The `clap` arguments |
| `bridge` | A thin Xilem adapter over `tgrs_app::bridge` |
| `state` | The GUI's state: sign-in, the chat list, the open timeline, the composer, previews, overlays |
| `screens` | The screens: sign-in, the workspace, the sidebar, the chat pane, the overlays |
