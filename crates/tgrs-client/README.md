# tgrs-client

Backend-agnostic Telegram client facade for `tgrs`.

- **Depends on**: `tgrs-core`, `tgrs-i18n`, and optional backend adapters (`tgrs-tdlib` behind the `tdlib` feature).
- **Owns**: unified `Client`, `Requests`, `Files`, `Store` (re-exported from `tgrs-core`), and `capabilities()`, selecting the active backend by Cargo feature and `[telegram] backend` config.
- **Never**: leaks backend-specific types (`tdlib-rs`, `grammers`) to callers, or touches UI rendering, config files, or CLI parsing.
