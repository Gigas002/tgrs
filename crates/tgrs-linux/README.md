# tgrs-linux

What Linux does for [tgrs-app](../tgrs-app/README.md): the services of Wayland, XDG and D-Bus.
[tgrs-windows](../tgrs-windows/README.md) has the same functions for Windows, and `tgrs-app`
picks one of the two in a single place, so a function added here is added there too. On Windows
the crate is empty and brings no dependencies in.

May depend on: `tgrs-i18n`, for the errors that name a portal; restricted libraries: `ashpd`,
`wl-clipboard-rs`
([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `clipboard` | The clipboard by MIME type, through the data-control protocol of Wayland compositors |
| `dialog` | The file dialog, through the XDG desktop portal (feature `file-chooser`) |
| `dirs` | The XDG base directories |
| `files` | Which files are programs, `file://` URIs, opening files and links through the portal |
| `motion` | Whether the desktop asks programs to move less, through the portal |
| `notifications` | Notifications through the D-Bus server, and the click on one (feature `notifications`) |
| `process` | Running programs in the background, without a window of their own |
