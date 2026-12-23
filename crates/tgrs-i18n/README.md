# tgrs-i18n

Every text a user of tgrs reads, for every crate that has one.

- **Layer**: Resources (`crates/README.md`).
- **Depends on**: no workspace crates; restricted library: `fluent-bundle`.
- **Owns**: `t!("key", name = value)` and the loader behind it, for the Fluent files of
  [assets/locales/](../../assets/locales/), which are built into the binary. Its tests read
  the workspace's sources: every key used exists with its arguments, and every message is
  used.
