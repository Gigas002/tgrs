# `tgrs-engine`

Native Rust Telegram backend engine for `tgrs`.

## Ownership

- **Keychain-backed auth-key encryption** (`keyring_crypto`): authenticated encryption
  (`ChaCha20-Poly1305`) for MTProto auth keys and session secrets with `Zeroizing` key material.
- **Persistent storage** (`db`): dedicated schema in `<database_dir>/engine.db` (never touches
  TDLib's database files). Default backend is `rusqlite` linked against system `libsqlite3`;
  experimental `turso` backend is available behind `--features turso`.
- **Request scheduler** (`scheduler`): single flood-wait-respecting scheduler with priority lanes
  and Telegram RPC error parsing (`FLOOD_WAIT`, `FILE_REFERENCE_EXPIRED`, `MIGRATE`, `AUTH_KEY`).
- **Updates** (`transport/grammers/updates`, `updates`): Telegram's updates from the sign-in until
  the client closes, those missed since the last run first; the chats, messages and files they
  change, or remove.
- **File cache, transport abstraction, client, and replay verifier** (`files`, `transport`,
  `client`, `replay`).

## Deliberately omitted

- Secret chats (`BackendCapabilities::secret_chats == false`).
- Self-destructing media: such a message is a text that sends the user to their phone.
- Reading or writing TDLib's database directory or `td.binlog`.
