# tgrs

An unofficial Telegram client for Linux (TUI and GUI frontends) that uses the Telegram API. The GUIs (`tgrs-egui`, `tgrs-gpui`, `tgrs-rune` and `tgrs-xilem`) also build on [Windows](#windows).

Originally a fork of [tgt](https://github.com/FedericoBruzzone/tgt) by Federico Bruzzone.

> **Disclaimer**: `tgrs` is an unofficial client and is not affiliated with or endorsed by Telegram. It uses the official Telegram API without reproducing Telegram's logo or branding. For account recovery or login issues, contact Telegram directly at `recover@telegram.org`.

## Installation

### Requirements

On Linux, `tgrs` does not download or bundle any native library. Install these system-wide with your package manager before building:

| Dependency                                      | Required for               | Notes                                                                                                                                                              |
| ----------------------------------------------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [TDLib](https://github.com/tdlib/td) (`tdjson`) | `tdlib` (default)          | Must be discoverable via `pkg-config` (`pkg-config --modversion tdjson`). Version must match the one expected by [tdlib-rs](https://github.com/Gigas002/tdlib-rs). Not required when building with `--no-default-features --features ...,grammers`. |
| `sqlite3` (`libsqlite3`)                        | `grammers` + `sqlite`      | System `libsqlite3` for `tgrs-engine`'s default persistent store (`rusqlite`). Not required when using `turso` without `sqlite`.                                   |
| `pkg-config`                                    | `tdlib`, `sqlite`, desktop | Used to locate native libraries.                                                                                                                                   |
| `xdg-desktop-portal` and a backend              | `file-chooser` (default)  | The desktop's file dialog for sending files, e.g. `xdg-desktop-portal-gtk`, `-kde` or `-cosmic`; without one, the built-in file explorer is used.                 |
| `xdg-open` (`xdg-utils`)                        | opening media             | Media is opened with your default applications, e.g. mpv for videos and audio, an image viewer for photos.                                                         |
| D-Bus (`libdbus-1`)                             | `keychain`, `file-chooser` | Found with `pkg-config` (`dbus-1`); talks to the keychain and the desktop portal.                                                                                                       |
| A Secret Service provider                       | `keychain` (default)      | E.g. GNOME Keyring or KeePassXC. Without one, `store = "auto"` leaves the TDLib database unencrypted.                                                              |
| A notification server                           | `notifications` (default) | E.g. mako, dunst or your desktop's own; reached over D-Bus.                                                                                                        |

### Windows

The four GUIs build on Windows, with the `grammers` backend: TDLib's binding is for Linux. The TUI, `tgrs-ratatui`, doesn't. They need Rust's MSVC toolchain with the Visual Studio C++ build tools, and none of the libraries above: SQLite is built in, and files, notifications and the key of the session go through Windows itself (its file dialog, toasts and Credential Manager).

The repository has symbolic links, which Git for Windows checks out as text files unless told otherwise, and then the build doesn't find the assets. Turn on Developer Mode in Windows' settings, which lets programs create links, and clone with them:

```sh
git clone -c core.symlinks=true https://github.com/Gigas002/tgrs
```

In a clone made without that, run `git config core.symlinks true`, delete `crates/tgrs-assets/assets`, `crates/tgrs-i18n/locales` and `.claude/skills`, and get them back with `git checkout -- <path>`.

```sh
cargo build --release -p tgrs-rune --no-default-features --features file-chooser,grammers,jxl,keychain,media-preview,notifications,sponsored-messages,sqlite
```

For another GUI, put `tgrs-egui`, `tgrs-gpui` or `tgrs-xilem` in place of `tgrs-rune`. The program is `target/release/tgrs-rune.exe`, or the other name; `--demo` runs it with sample chats and no account. To sign in, choose the backend in `%APPDATA%\tgrs\config.toml` first, for the default is TDLib everywhere:

```toml
[telegram]
backend = "grammers"
```

### Build features

Build features can be combined (e.g. `cargo build --release --no-default-features --features media-preview` for previews without the keychain).

| Feature              | Description                                                                                                                                                                     |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `default`            | Enables `file-chooser`, `jxl`, `keychain`, `media-preview`, `notifications`, `sponsored-messages`, `sqlite` (weak), and `tdlib`.                                                |
| `tdlib`              | Compile the TDLib backend (`tgrs-tdlib`). Enabled by default; without any compiled backend (`tdlib` or `grammers`), only `--demo` and tests run.                                |
| `grammers`           | Compile the native Rust MTProto backend engine (`tgrs-engine` on our independent `grammers` fork). Select at runtime with `[telegram] backend = "grammers"`.                    |
| `sqlite`             | Default persistent SQLite storage (`rusqlite` / system `libsqlite3`) inside `tgrs-engine` when `grammers` is enabled (weak dependency: adds nothing to `tdlib`-only builds).    |
| `turso`              | Experimental pure-Rust SQLite-compatible storage (`turso`) inside `tgrs-engine`. Can be combined with `grammers` without `sqlite` or `tdlib` for a pure-Rust backend build.     |
| `file-chooser`       | Pick files to send in the desktop's file dialog, through the XDG desktop portal on D-Bus. See `app.file_chooser` in `config.toml`.                                              |
| `jxl`                | Send JPEG XL images as photos: Telegram takes none, so they are converted to JPEG first (jxl-rs), as Telegram Desktop does. Adds about 2.6 MB.                                  |
| `keychain`           | Encrypt the TDLib database (your login session) with a key kept in the system keychain (Secret Service). See `[credentials]` in `config.toml`.                                  |
| `media-preview`      | Image previews in the chat: photos, static stickers and the thumbnails of videos, GIFs, video messages and files.                                                               |
| `notifications`      | Desktop notifications for new messages, following each chat's Telegram notification settings. See `[notifications]` in `config.toml`.                                           |
| `sponsored-messages` | Show official Telegram sponsored messages in public channels (enabled by default; a build without this feature does not comply with Telegram API terms §3.3).                    |

## Documentation

- [Usage](docs/USAGE.md): navigation, chats, messages, media, configuration, keybindings and themes.
- [Architecture](docs/ARCHITECTURE.md): how the code is organized.
- [Feature matrix](docs/TELEGRAM_FEATURE_MATRIX.md): what Telegram features `tgrs` supports.
- [Compliance](docs/COMPLIANCE.md): Telegram API Terms of Service and MTProto security checklist.
