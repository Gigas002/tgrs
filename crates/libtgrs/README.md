# libtgrs

tgrs's domain: the Telegram client on TDLib, the store of what TDLib told it, and the model
the UI reads. It parses no command line, starts no logging, reads no config file and draws
nothing; callers pass resolved values in. The `tgrs` binary is its frontend.

May depend on: no other crate of this workspace; restricted libraries: `serde_json`,
`tdlib-rs` ([docs/CRATES.md](../docs/CRATES.md)).

| Module | What |
| ------ | ---- |
| `client` | The TDLib client: logging in (`auth`, the `Authenticator` port), the updates into the store (`updates`), requests, and TDLib's synchronous calls (`execute`, the one `unsafe` FFI call) |
| `store` | What TDLib told the client, shared with the UI: chats, users, the open chat's messages (`open_chat`), topics, transfers |
| `model` | Plain values the UI reads: chat list rows, messages and media, profiles, privacy and notification settings, sessions, stickers, downloads |

TDLib (`tdjson`) is linked from the system, found with `pkg-config`.
