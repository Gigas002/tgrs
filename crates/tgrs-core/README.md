# tgrs-core

Pure domain model, rules, formatting helpers, and open-chat message cache for `tgrs`.

- **Layer**: Domain (`crates/README.md`).
- **Depends on**: no workspace crates, no IO, no `tdlib-rs`, no UI toolkits; restricted library: `fluent-bundle`.
- **Owns**: domain identifiers, chat/message/media/profile/privacy/notification/session/sticker/storage/topic/transfer/inline-query types, username & inline-query parsers, timestamp/size/duration formatters, `OpenChatMessageStore`, and `i18n`: the texts of every frontend, `t!("key")`, from the Fluent files of [assets/locales/](../../assets/locales/), embedded.
