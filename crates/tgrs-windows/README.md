# tgrs-windows

What Windows does for tgrs, in place of the Wayland, XDG and D-Bus services that
[tgrs-app](../tgrs-app/README.md) uses on Linux, behind the same functions. On other systems
the crate is empty and brings no dependencies in.

May depend on: no workspace crate; restricted libraries: `clipboard-win`, `image`, `open`, `rfd`,
`windows-native-keyring-store` ([crates/README.md](../README.md)). Their versions are in this
crate's manifest.

| Module | What |
| ------ | ---- |
| `clipboard` | The clipboard by MIME type: text, copied files, images; a bitmap as a PNG (feature `images`) |
| `dialog` | The file dialog (feature `file-chooser`) |
| `dirs` | `%USERPROFILE%`, `%APPDATA%` and `%LOCALAPPDATA%` under their XDG names |
| `files` | Which files are programs, which names are allowed, `file://` URIs, opening files and links |
| `keychain` | Credential Manager (feature `keychain`) |
