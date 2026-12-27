# tgrs-linux

What Linux does for [tgrs-app](../tgrs-app/README.md): the services of Wayland, XDG and D-Bus.
[tgrs-windows](../tgrs-windows/README.md) has the same functions for Windows, and `tgrs-app`
picks one of the two in a single place, so a function added here is added there too. On Windows
the crate is empty and brings no dependencies in.

May depend on: no workspace crate; restricted libraries: `wl-clipboard-rs`
([crates/README.md](../README.md)).

| Module | What |
| ------ | ---- |
| `clipboard` | The clipboard by MIME type, through the data-control protocol of Wayland compositors |
| `dialog` | The file dialog, through the XDG desktop portal (feature `file-chooser`) |
