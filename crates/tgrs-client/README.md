# tgrs-client

Backend-agnostic Telegram client facade for `tgrs`.

- **Depends on**: `tgrs-core`, `tgrs-i18n`, and backend adapters (`tgrs-engine` behind the default `grammers` feature, `tgrs-tdlib` behind the optional `tdlib` feature).
- **Owns**: unified `Client`, `Requests`, `Files`, `Store` (re-exported from `tgrs-core`), and `capabilities()`, selecting the active backend by Cargo feature and `[telegram] backend` config.
- **Never**: leaks backend-specific types (`tdlib-rs`, `grammers`) to callers, or touches UI rendering, config files, or CLI parsing.
