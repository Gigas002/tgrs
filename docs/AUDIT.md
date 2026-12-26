# Audit

This document records whole-project audits of `tgrs`: bugs, performance, security and
robustness, compliance, usability, code quality/tests/hygiene, and architecture/layers.
Each finding states severity (**high**, **medium**, **low**) and status (**Fixed** with
commit SHA, **Accepted** with reason, or **OK**).

---

## Audit 2 — Compliance, Backend Facade (`tgrs-client`), and Native Engine (`tgrs-engine`) (2026-12-25)

Audited branch `feat/grammers-migration` (`b5e8672`..`a409b50`) covering:
- Phase 1: Telegram API terms compliance (`appear_online`/`send_typing` removal, unofficial
  notice & `recover@telegram.org`, default-on `sponsored-messages` feature, `docs/COMPLIANCE.md`).
- Phase 2: Backend-neutral `tgrs-core` types & `Store` + `tgrs-client` facade (zero `tdlib-rs`
  outside `tgrs-tdlib`).
- Phase 5: New `tgrs-engine` crate (`keyring_crypto`, `db` on `rusqlite`/optional `turso`,
  flood-wait `scheduler`, `files`, `updates`, `transport`, `client`) wired behind optional
  `grammers` and `turso` Cargo features (`tdlib` kept as default).
- Phase 6: Sanitized update replay verifier (`tgrs-engine::replay`) comparing live and
  cold-restart `tgrs-engine` state against TDLib store semantics, including a 6-hour offline
  gap recovered via `updates.getDifference`.

### 1. Method

- Static inspection of every new and modified crate (`tgrs-core`, `tgrs-client`, `tgrs-engine`,
  `tgrs-tdlib`, `tgrs-app`, and all five frontends) for `unsafe`, secret leakage in `Debug`/logs,
  filesystem permissions, unbounded allocations/writes, `can_be_forwarded` enforcement, and
  removed privacy toggles.
- Full workspace gates across all 17 crates and 3 feature levels (`--no-default-features`,
  default, `--all-features`), plus TDLib-free compilation of all five frontends
  (`--no-default-features --features grammers`).
- 20× stress test on `tgrs-engine --all-features`.
- Release-mode storage benchmarks (`cargo test -p tgrs-engine --release --all-features -- bench_sqlite_vs_turso_storage --ignored --nocapture`) comparing `SqliteStorage` (`rusqlite` 0.44 + system `libsqlite3` 3.55.0) vs `TursoStorage` (`turso` 0.8.4) on disk.
- Offline `cargo deny check licenses bans sources` (advisory DB refresh skipped offline; noted in §8).

### 2. Security & Robustness

| Area | Finding | Status |
| ---- | ------- | ------ |
| `ProxyKind` / `AuthChallenge` / `EngineShared` `Debug` | `ProxyKind` derived `Debug` (would print SOCKS5/HTTP passwords and MTProto proxy secrets if formatted directly); `AuthChallenge::Authorized` held plain `Vec<u8>` and printed raw MTProto `auth_key` bytes in `Debug`; `EngineShared` held `database_encryption_key` in plain `String`. Added custom redacting `Debug` impls, wrapped `auth_key` and `encryption_key` in `Zeroizing`, and added regression tests. | Fixed, medium (`6009d16`) |
| On-disk DB & file cache permissions | `engine.db` and `<database_dir>/files/` inherited default process umask instead of owner-only permissions. Enforced Unix `0700` on parent/files directories and `0600` on `engine.db` and cached files, with regression tests. | Fixed, low (`08c34f6`) |
| Unbounded file download | `FileManager::download` kept appending chunks until `eof = true` without a size ceiling, allowing a buggy/malicious transport to exhaust disk space. Added `MAX_DOWNLOAD_BYTES` (4 GiB Telegram upper bound) with partial-file cleanup and regression test. | Fixed, medium (`08c34f6`) |
| Auth-key AEAD | `keyring_crypto` uses `ChaCha20-Poly1305` with domain-separated SHA-256 key derivation, fresh 96-bit `getrandom` nonces, `dc_id` AAD, `Zeroizing` key buffers, and explicit `TGRSKEY1` / `TGRSRAW1` format tags; rejects wrong key, wrong AAD, truncation, and tampering. | OK |
| `unsafe` code | Workspace-wide `unsafe_code = "forbid"`; grep across `tgrs-core`, `tgrs-client`, `tgrs-engine`, and `tgrs-tdlib` confirmed zero `unsafe` blocks. | OK |
| Dependencies (`cargo deny`) | `cargo deny check advisories licenses bans sources` passes (`advisories ok, bans ok, licenses ok, sources ok`) across all 17 crates including `grammers-*`, `rusqlite`, and `turso`. | OK |

### 3. Performance

Measured in release mode (`--release --all-features`) on local disk (`tempdir`) for 1,000
messages batch insert, 20 × 50 paginated reads (`load_messages`), and 200-chat upsert + full
reload (`upsert_chat` + `load_chats`):

| Backend | Operation | Before | After (`a409b50`) | Notes |
| ------- | --------- | ------ | ----------------- | ----- |
| `sqlite` (`rusqlite` 0.44 / system `libsqlite3` 3.55.0) | Insert 1,000 messages | 2.10 ms | 2.16 ms | Already uses single transaction + `prepare_cached` + WAL |
| `sqlite` (`rusqlite` 0.44) | 20 × 50 paginated reads | 1.27 ms | 1.34 ms | Indexed by `(chat_id, topic_id, message_id DESC)` |
| `sqlite` (`rusqlite` 0.44) | Upsert + load 200 chats | 2.75 ms | 2.72 ms | |
| `turso` (`0.8.4`, `default-features = false`) | Insert 1,000 messages | **33.79 ms** | **8.21–8.63 ms** | **~4.0× faster** after batching in `BEGIN`/`COMMIT` + `prepare_cached` |
| `turso` (`0.8.4`) | 20 × 50 paginated reads | 2.23 ms | 1.98–2.22 ms | |
| `turso` (`0.8.4`) | Upsert + load 200 chats | 4.38 ms | 4.65–4.67 ms | |

Measured side-by-side in release mode (`--release`) for 1,000 identical messages through
`tgrs-tdlib` (`tdlib-rs` JSON FFI + `message_entry_from_td` + `OpenChatMessageStore`) vs
`tgrs-engine` (`grammers-tl-types` binary TL + `message_from_tl` + `OpenChatMessageStore`):

| Metric (1,000 identical messages) | `tdlib-rs` (`tgrs-tdlib`) | `grammers` (`tgrs-engine`) | Ratio |
| --------------------------------- | ------------------------- | -------------------------- | ----- |
| Avg wire/FFI payload size | 1,208 B (JSON FFI) | 156 B (binary TL) | **7.7× smaller** |
| Encode 1,000 messages | 3.175 ms | 0.256 ms | **12.4× faster** |
| Decode 1,000 messages | 7.947 ms | 1.576 ms | **5.0× faster** |
| Convert to `MessageEntry` | 0.514 ms | 0.345 ms | **1.5× faster** |
| Insert into `OpenChatMessageStore` | 0.827 ms | 0.633 ms | **1.3× faster** |
| **Total pipeline (in-memory)** | **12.464 ms** | **2.811 ms** | **4.4× faster** |

| Area | Finding | Status |
| ---- | ------- | ------ |
| `TursoStorage::upsert_messages` & `delete_chat` | Executed one autocommit SQL statement per message without a transaction or prepared statement (16× slower than SQLite on 1,000-message batch inserts). Wrapped in explicit `BEGIN`/`COMMIT` (`ROLLBACK` on error) with `prepare_cached`, improving throughput 4.1× (33.79 ms → 8.21 ms). | Fixed, medium (`a409b50`) |
| Default storage choice | `rusqlite` linked against system `libsqlite3` remains ~3.8× faster than `turso` on batch writes and ~1.5× faster on reads; confirmed keeping `sqlite` as default and `turso` opt-in. | OK |

### 4. Telegram API Compliance

| Area | Finding | Status |
| ---- | ------- | ------ |
| Protected content (`can_be_forwarded`, terms §3.1) | `tgrs-engine::client::Requests::forward_messages` previously delegated straight to transport without rejecting locally known protected messages (`!can_be_forwarded()`). Added local check returning `CHAT_FORWARDS_RESTRICTED` with regression test. | Fixed, medium (`263cfe5`) |
| Online & typing status (terms §1.4) | Confirmed zero client-side toggles remain (`appear_online` / `send_typing` removed; legacy config keys ignored). | OK |
| Unofficial notice, logo, recovery email (terms §2.1–2.3) | Confirmed in `README.md`, `assets/locales/en/{session,cli}.ftl`, and all five frontends; no Telegram logo in `assets/icons/`. | OK |
| Sponsored messages (terms §3.3) | Default-on `sponsored-messages` Cargo feature implemented across `tgrs-tdlib`, `tgrs-engine`, `tgrs-client`, `tgrs-app`, and all five frontends, with README warning when disabled. | OK |
| App credentials (terms §1.1) | Still uses TDLib example `api_id` `94575` until maintainer registers `tgrs` at `my.telegram.org`. | Pending manual |

### 5. Code Quality, Tests, Architecture & Layers

| Area | Finding | Status |
| ---- | ------- | ------ |
| Rustdoc links | Four module-level intra-doc links in `tgrs-engine` failed under `RUSTDOCFLAGS=-D warnings`. Qualified paths; `scripts/gates.sh doc` passes across all 17 crates. | Fixed, low (`912d706`) |
| Crate boundaries (`crates` gate) | `scripts/gates.sh crates`: 17 crates follow `crates/README.md`; zero `tdlib-rs` outside `tgrs-tdlib`; all five frontends compile TDLib-free under `--no-default-features --features grammers`. | OK |
| Test matrix (3 feature levels) | Minimal (`--no-default-features`): **654 passed**, 0 failed (1 ignored). Default: **676 passed**, 0 failed (2 ignored). Full (`--all-features`): **678 passed**, 0 failed (3 ignored). | OK |
| Stress test | 20× runs of `tgrs-engine --all-features` (including Memory, SQLite, and Turso replay & storage suites): 0 failures. | OK |
| Formatting & spelling | `scripts/gates.sh fmt` and `scripts/gates.sh typos` pass. | OK |

### 6. Left Open (Requires Maintainer Action)

1. **Live `grammers` integration & audit**: Completed in `https://github.com/Gigas002/grammers` (`109087a`, see its `docs/AUDIT.md`) and wired into `tgrs-engine` via `GrammersTransport` (`c28271e`). All 5 frontends compile TDLib-free under `--no-default-features --features grammers` with real `grammers` linked.
2. **App credentials**: Keep registered `api_id` / `api_hash` in `~/.config/tgrs/config.toml` (`0600`) rather than committing `api_hash` to a public repo; decide release credential injection before shipping binaries.
3. **Live Telegram test-DC smoke check**: Run with `use_test_dc = true` and synthetic test-DC phone `+999662XXXX` (code `22222`, no spare SIM needed) before switching the default backend from `tdlib` to `grammers`.

---

## Audit 1 — Post-Architecture Refactor (2026-12-07, from `2d7a6bc`)

### 1. Method

Read what the refactor (milestone 1 of [PLAN.md](PLAN.md)) wrote or moved: tgrs-tui-ui, the
screens as state + view model + view, the message widget; and, across the workspace, every
`unwrap`/`expect` outside tests and everything printed outside ratatui. Findings were
reproduced with unit tests against the store and the view models. Never touched: a real
Telegram account (the tests run on fixtures, never TDLib's network). Gates at the three
feature levels (664, 683 and 683 tests), clippy, `cargo deny check`, typos, coverage.

### 2. Bugs

| Area | Finding | Status |
| ---- | ------- | ------ |
| Chat header | A private chat's title read "Last seen LastWeek", "Last seen LastMonth " (TDLib's variant names, a stray space) and "Empty" for an unknown status. It uses the profile's wording: "Last seen within a week". | Fixed, low (469691d) |
| Chat search | The search bar's cursor stood at the typed text's length in bytes: past the end after Cyrillic or CJK text. It uses the width in columns. | Fixed, low (4b54354) |

### 3. Performance

Not measured: tgrs does its work after logging in to Telegram, and this audit used no
account. The refactor moved code between crates and screens without changing what runs
per frame; its goldens matched frame for frame (PLAN.md, 1.5).

### 4. Security and robustness

| Area | Finding | Status |
| ---- | ------- | ------ |
| Terminal escapes | Messages, names and captions reach the terminal only through ratatui, whose buffer drops control characters (checked with a probe drawing `ESC ]0;…BEL` and `ESC [2J`). | OK |
| Login prompts | Before the TUI starts, the login link and TDLib's error messages are printed as they come. They come from Telegram's servers, not from other users. | Accepted |
| Panics | The `unwrap`s left outside tests are on the action channel, which lives as long as the app, and on map entries the app inserts at start-up: internal invariants, not input. | OK |
| File explorer | It starts in the home directory, or the working directory if home can't be read, and panics if neither can. | Accepted, low: tgrs can't send files then anyway |
| Dependencies | `cargo deny check` passes (part of the gates). | OK |

### 5. Code quality, tests and hygiene

| Area | Finding | Status |
| ---- | ------- | ------ |
| Coverage | 67.38 % of lines (`scripts/coverage.sh` with the system's LLVM tools). | OK |
| Gates | fmt, typos, crates, deny, clippy and tests at three levels, docs: pass on every commit. | OK |
| Flaky tests | `scripts/stress.sh 20`: 20 × 5 binaries, 0 failures. CI still ran the tests with `--test-threads=1`, kept from the old CI; it runs them in parallel now. | Fixed (f7f8851) |

---

## Re-running the Audit

```sh
scripts/gates.sh
cargo test -p tgrs-engine --release --all-features -- bench_sqlite_vs_turso_storage --ignored --nocapture
scripts/stress.sh 20
LLVM_COV=/usr/bin/llvm-cov LLVM_PROFDATA=/usr/bin/llvm-profdata scripts/coverage.sh
```
