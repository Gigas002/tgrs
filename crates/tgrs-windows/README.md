# tgrs-windows

What Windows does for [tgrs-app](../tgrs-app/README.md), with the same functions as
[tgrs-linux](../tgrs-linux/README.md). On other systems the crate is empty and brings no
dependencies in.

May depend on: no workspace crate; restricted libraries: `clipboard-win`, `image`, `open`, `rfd`,
`rusqlite` ([crates/README.md](../README.md)). `rusqlite` is only for the feature `sqlite`,
which builds SQLite into tgrs; `tgrs-engine` is what uses it, and without `tgrs-app` in the
build it looks for the system's SQLite on Windows too.

| Module | What |
| ------ | ---- |
| `clipboard` | The clipboard by MIME type: text, copied files, images; a bitmap as a PNG (feature `images`) |
| `dialog` | The file dialog (feature `file-chooser`) |
| `dirs` | `%USERPROFILE%`, `%APPDATA%` and `%LOCALAPPDATA%` under their XDG names |
| `files` | Which files are programs, which names are allowed, `file://` URIs, opening files and links |
| `motion` | Nothing: tgrs doesn't know there whether programs are to move less |
| `notifications` | Clickable toasts with bounded click-waiter cap (feature `notifications`) |
| `process` | Running programs in the background, without a window of their own |
