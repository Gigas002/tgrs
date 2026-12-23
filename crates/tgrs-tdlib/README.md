# tgrs-tdlib

TDLib conversion and client adapter layer for `tgrs`.

- **Layer**: Backend adapter (`crates/README.md`).
- **Depends on**: `tgrs-core`, `tdlib-rs`, `serde_json`, `tokio`, `tracing`, `jiff`.
- **Owns**:
  - `convert/`: conversions between `tdlib-rs` types/enums and `tgrs-core` domain models.
  - `store/`: TDLib-backed in-memory state store projecting TDLib updates into `tgrs-core` models.
  - `client/`: async TDLib client wrapper (`auth/`, `logging/`, `updates/`).
- **Never**: replaces `tdlib-rs` or touches UI rendering, config files, or CLI parsing.
