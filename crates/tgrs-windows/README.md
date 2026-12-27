# tgrs-windows

What Windows does for tgrs, in place of the Wayland, XDG and D-Bus services that
[tgrs-app](../tgrs-app/README.md) uses on Linux, behind the same functions. On other systems
the crate is empty and brings no dependencies in.

May depend on: no workspace crate; restricted libraries: `clipboard-win`, `image`, `open`, `rfd`,
`rusqlite`, `windows-native-keyring-store` ([crates/README.md](../README.md)). `rusqlite` is only
for the feature `sqlite`, which builds SQLite into tgrs; `tgrs-engine` is what uses it, and
without `tgrs-app` in the build it looks for the system's SQLite on Windows too.

| Module | What |
| ------ | ---- |
| `clipboard` | The clipboard by MIME type: text, copied files, images; a bitmap as a PNG (feature `images`) |
| `dialog` | The file dialog (feature `file-chooser`) |
| `dirs` | `%USERPROFILE%`, `%APPDATA%` and `%LOCALAPPDATA%` under their XDG names |
| `files` | Which files are programs, which names are allowed, `file://` URIs, opening files and links |
| `keychain` | Credential Manager (feature `keychain`) |
