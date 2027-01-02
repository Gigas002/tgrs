# tgrs

An unofficial Telegram client for Linux (TUI and GUI frontends) that uses the Telegram API. It also builds on [Windows](#windows).

Originally a fork of [tgt](https://github.com/FedericoBruzzone/tgt) by Federico Bruzzone.

> **Disclaimer**: `tgrs` is an unofficial client and is not affiliated with or endorsed by Telegram. It uses the official Telegram API without reproducing Telegram's logo or branding. For account recovery or login issues, contact Telegram directly at `recover@telegram.org`.

## Theming showcase

The entire visual layout and identity of `tgrs` is driven by a single hot-reloading [`theme.toml`](examples/theme.toml) file—from a Telegram Desktop-like look (`base = "tdesktop"`) to a completely rearranged custom messenger with flipped panels, horizontal chat strips, custom SVG icon directories, click-through animated GIF/TGS/WebM overlays (`[[decorations]]`), custom sign-in/QR branding, and opt-in sound packs (`[sounds]`). Both screenshots below are the **exact same `tgrs-rune --demo` binary** with zero code changes:

| Telegram Desktop look (`base = "tdesktop"`) | Custom Y2K / Vaporwave HUD (`theme.toml` + assets) |
| :---: | :---: |
| ![tgrs-rune with base = "tdesktop"](docs/screenshots/theme-tdesktop.webp) | ![tgrs-rune with custom Y2K Vaporwave HUD theme](docs/screenshots/theme-y2k.webp) |

See [`examples/theme.toml`](examples/theme.toml) and [Usage → Theme](docs/USAGE.md#theme) for every token, panel, button, decoration, icon, and sound option.

## Installation

### Requirements

On Linux, `tgrs` does not download or bundle any native library. Install these system-wide with your package manager before building:

| Dependency                                      | Required for               | Notes                                                                                                                                                              |
| ----------------------------------------------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [TDLib](https://github.com/tdlib/td) (`tdjson`) | `tdlib`                    | Only for the TDLib backend, which is off by default. Must be discoverable via `pkg-config` (`pkg-config --modversion tdjson`). Version must match the one expected by [tdlib-rs](https://github.com/Gigas002/tdlib-rs). |
| `sqlite3` (`libsqlite3`)                        | `grammers` + `sqlite` (default) | System `libsqlite3` for `tgrs-engine`'s persistent store (`rusqlite`). Not required when using `turso` without `sqlite`.                                   |
| `pkg-config`                                    | `tdlib`, `sqlite`, desktop | Used to locate native libraries.                                                                                                                                   |
| `xdg-desktop-portal` and a backend              | `file-chooser` (default)  | The desktop's file dialog for sending files, e.g. `xdg-desktop-portal-gtk`, `-kde` or `-cosmic`; without one, the built-in file explorer is used.                 |
| `xdg-open` (`xdg-utils`)                        | opening media             | Media is opened with your default applications, e.g. mpv for videos and audio, an image viewer for photos.                                                         |
| `ffmpeg`, with `libvpx`                         | `playback` (default)      | Optional: moves GIFs and video stickers in the graphical frontends. Without it they are still pictures; animated stickers move all the same.                       |
| D-Bus (`libdbus-1`)                             | `keychain`, `file-chooser` | Found with `pkg-config` (`dbus-1`); talks to the keychain and the desktop portal.                                                                                                       |
| A Secret Service provider                       | `keychain` (default)      | E.g. GNOME Keyring or KeePassXC. Without one, `store = "auto"` leaves the database unencrypted.                                                              |
| A notification server                           | `notifications` (default) | E.g. mako, dunst or your desktop's own; reached over D-Bus.                                                                                                        |

### Windows

All frontends build on Windows with their default features; only the `tdlib` feature doesn't, as TDLib's binding is for Linux. They need Rust's MSVC toolchain with the Visual Studio C++ build tools, and none of the libraries above: SQLite is built in, and files, notifications and the key of the session go through Windows itself (its file dialog, toasts and Credential Manager).

The repository has symbolic links, which Git for Windows checks out as text files unless told otherwise, and then the build doesn't find the assets. Turn on Developer Mode in Windows' settings, which lets programs create links, and clone with them:

```sh
git clone -c core.symlinks=true https://github.com/Gigas002/tgrs
```

In a clone made without that, run `git config core.symlinks true`, delete `crates/tgrs-assets/assets`, `crates/tgrs-i18n/locales` and `.claude/skills`, and get them back with `git checkout -- <path>`.

```sh
cargo build --release -p tgrs-rune
```

For another frontend, put `tgrs-gpui`, `tgrs-ratatui` or `tgrs-xilem` in place of `tgrs-rune`. The program is `target/release/tgrs-rune.exe`, or the other name; `--demo` runs it with sample chats and no account.

### Build features

Build features can be combined (e.g. `cargo build --release --no-default-features --features media-preview` for previews without the keychain).

| Feature              | Description                                                                                                                                                                     |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `default`            | Enables `bot-keyboards`, `cdn`, `contacts`, `extended-profile`, `file-chooser`, `grammers`, `keychain`, `media-preview`, `notifications`, `playback` (not in the terminal), `scheduled-messages`, `sponsored-messages`, `sqlite`, and `timed-ttl`. |
| `tdlib`              | Compile the TDLib backend (`tgrs-tdlib`), the backup for the default one: `cargo build --release -p tgrs-rune --features tdlib`, then `[telegram] backend = "tdlib"`. Linux only. |
| `grammers`           | Compile the native Rust MTProto backend engine (`tgrs-engine` on our independent `grammers` fork), the default. Without any compiled backend (`grammers` or `tdlib`), only `--demo` and tests run. |
| `sqlite`             | Default persistent SQLite storage (`rusqlite` / system `libsqlite3`) inside `tgrs-engine` when `grammers` is enabled (weak dependency: adds nothing to `tdlib`-only builds).    |
| `turso`              | Experimental pure-Rust SQLite-compatible storage (`turso`) inside `tgrs-engine`. Can be combined with `grammers` without `sqlite` or `tdlib` for a pure-Rust backend build.     |
| `file-chooser`       | Pick files to send in the desktop's file dialog, through the XDG desktop portal on D-Bus. See `app.file_chooser` in `config.toml`.                                              |
| `jxl`                | Opt-in (off by default, included in release binaries): send JPEG XL images as photos by converting them to JPEG first (`jxl-rs`), as Telegram Desktop does. Adds about 2.6 MB.  |
| `keychain`           | Encrypt the database (your login session) with a key kept in the system keychain (Secret Service). See `[credentials]` in `config.toml`.                                  |
| `media-preview`      | Image previews in the chat: photos, static stickers and the thumbnails of videos, GIFs, video messages and files; a picture behind the messages.                                                             |
| `notifications`      | Desktop notifications for new messages, following each chat's Telegram notification settings. See `[notifications]` in `config.toml`.                                           |
| `playback`           | Stickers and GIFs that move, in the graphical frontends. Video stickers and most GIFs need the program `ffmpeg` too: without it they are still pictures. See `[media] autoplay` in `config.toml`. |
| `sponsored-messages` | Show official Telegram sponsored messages in public channels (enabled by default; a build without this feature does not comply with Telegram API terms §3.3).                    |
| `cdn`                | Enabled by default: SHA-256 & RSA-verified Telegram CDN file downloads inside `tgrs-engine` (zero extra dependencies).                                                          |
| `timed-ttl`          | Enabled by default: timed mute durations, per-chat & global auto-delete timers, account self-destruct TTL, and outgoing message `Seen by` list (`#49`).                         |
| `contacts`           | Enabled by default: searchable Contacts book (`Ctrl+J`), add/delete/share contacts, and shared contact cards (`#50`).                                                           |
| `scheduled-messages` | Enabled by default: scheduled messages (date/time & send-when-online), scheduled queue management, and local Message Stash (`Ctrl+S`) (`#51`).                                  |
| `bot-keyboards`      | Enabled by default: bot inline keyboards (callback answers, URL, copy text, switch-inline), custom reply keyboards, and `/start` button (`#52`).                                |
| `extended-profile`   | Enabled by default: connected Login Widget websites, scannable `t.me` profile QR codes, birthday/personal-channel/accent-color editor, and phone privacy mask (`#53`).          |
| `tdesktop-theme`     | Opt-in (off by default, included in release binaries): `tgrs-tdesktop-theme` converter (`.tdesktop-theme` / `.tdesktop-palette` ↔ `theme.toml`) plus Telegram Cloud Themes & Cloud Theme Editor (`#75`). |
| `theme-sounds`       | Opt-in (off by default, included in release binaries): custom `[sounds]` WAV/OGG/FLAC/MP3 sound packs in `theme.toml` played via `rodio` (`receive`, `send`, `mention`, `click`). |

## Documentation

- [Usage](docs/USAGE.md): navigation, chats, messages, media, configuration, keybindings and themes.
- [Architecture](docs/ARCHITECTURE.md): how the code is organized.
- [Feature matrix](docs/TELEGRAM_FEATURE_MATRIX.md): what Telegram features `tgrs` supports.
- [Compliance](docs/COMPLIANCE.md): Telegram API Terms of Service and MTProto security checklist.

## License

`tgrs` is licensed under the GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`); see [LICENSE](LICENSE). Upstream [`tgt`](https://github.com/FedericoBruzzone/tgt) and third-party notices are kept in [NOTICE](NOTICE).
