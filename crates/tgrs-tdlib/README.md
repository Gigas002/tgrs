# tgrs-tdlib

TDLib conversion and client adapter layer for `tgrs`.

- **Layer**: Backend adapter (`crates/README.md`).
- **Depends on**: `tgrs-core`, `tgrs-i18n`, `tdlib-rs`, `serde_json`, `tokio`, `tracing`, `jiff`.
- **Owns**:
  - `convert/`: conversions between `tdlib-rs` types/enums and `tgrs-core` domain models.
  - `client/`: async TDLib client wrapper (`auth/`, `logging/`, `updates/`) populating `tgrs_core::store::Store`.
- **Never**: replaces `tdlib-rs` or touches UI rendering, config files, or CLI parsing.
