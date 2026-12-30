# Audit

This document records whole-project audits of `tgrs`: bugs, performance, security and
robustness, compliance, usability, code quality/tests/hygiene, and architecture/layers.
Each finding states severity (**high**, **medium**, **low**) and status (**Fixed** with
commit SHA, **Accepted** with reason, or **OK**).

---

## Audit 3 — Whole-Workspace Audit (Post-M4/M5, 18 Crates) (2026-12-30, from `a72dc33`)

Audited branch `chore/audit` (branched after M4 `#43`–`#48` and M5 `#49`–`#53`/`#75`, starting
from `a72dc33` `chore: bump deps`) across all 18 workspace crates in six parts: bugs (§2),
performance (§3), security and robustness (§4), usability (§5), code quality/tests/hygiene
(§6), and architecture/layers (§7, against `docs/ARCHITECTURE.md` and `crates/README.md`).

### 1. Method

- Updated lockfile dependencies first (`cargo update` → `a72dc33`: `zbus` 6.10.0 → 6.11.0,
  `zbus_macros` 6.10.0 → 6.11.0, `zoter` 0.3.0 → 0.3.1); kept unapplied majors (`fontique`,
  `usvg`, pinned by Xilem) unchanged.
- Read every crate across the workspace (`tgrs-core`, `tgrs-tdesktop-theme`, `tgrs-engine`,
  `tgrs-tdlib`, `tgrs-client`, `tgrs-linux`, `tgrs-windows`, `tgrs-app`, `tgrs-assets`,
  `tgrs-i18n`, all 4 design systems, all 4 frontends, docs, CI workflows, and `deny.toml`).
- Every bug and security fix was reproduced first with a failing regression test proven to
  fail before the fix, then committed on its own with `scripts/gates.sh quick` passing.
- Never touched: real user config, real Telegram accounts, live Telegram network, or Windows
  runtime (Windows platform logic was unit-tested cross-platform on Linux via `#[cfg(test)]`).
- Final verification on `e69b1aa`: full `scripts/gates.sh` (`fmt`, `typos`, `crates`, `deny`,
  `clippy` and `test` at minimal/default/full, `doc`), `scripts/stress.sh 20`, interleaved
  release `scripts/measure.py -n 30` against an untouched `a72dc33` worktree, and
  `scripts/coverage.sh` (`cargo-llvm-cov`).

### 2. Bugs

| Area | Finding | Status |
| ---- | ------- | ------ |
| `tgrs-core` arithmetic & parsing panics | `parse_schedule_input` panicked on extreme/negative offsets; `format_size(i64::MIN)` overflowed negation; `Birthdate` accepted invalid dates; `TransferRecord::progress` divided by zero or overflowed; `Audience::next` and `ThemeDraft` hex validation had unchecked edge cases. Guarded with checked arithmetic and validation. | Fixed, high (`4708e94`) |
| `tgrs-core::store` deadlock & `Ord`/`Eq` mismatch | `sender_photo` held the `users` lock while acquiring `chats` (lock-order inversion against `chat_list`/`profile`); `OrderedChat` implemented `Ord` without matching `Eq` keys; `replace_message` silently dropped replacement entries when IDs mismatched. Fixed lock ordering, `Ord`/`Eq` consistency, and replacement insertion. | Fixed, high (`b639562`) |
| `tgrs-engine` CDN chunk alignment & download races | `FileManager` requested non-128 KiB chunks that failed Telegram CDN `FileHash` 128 KiB block verification and allowed concurrent downloads of the same `file_id` to corrupt `.part` files. Aligned `DEFAULT_CHUNK_SIZE = 128 * 1024`, added per-`file_id` `tokio::sync::Mutex` serialization, and truncated resumed `.part` files to block boundaries. | Fixed, high (`c527fb6`) |
| `tgrs-engine` message & queue data loss | `QueuedSend` and `StoredMessage` dropped `reply_quote`, `link_preview`, `contact`, and `reply_markup` across sends and DB restarts; `hydrate_from_db` could collide `next_local_id` with persisted `send_queue` entries. Preserved all fields in DB codec and initialized `next_local_id` below persisted queue IDs. | Fixed, high (`00fb530`) |
| `tgrs-engine` key rotation, Turso locking, and `log_out` wipe | Key rotation did not share the live `Arc<Mutex<Zeroizing<String>>>` with `EngineSessionAdapter` or roll back auth keys if record rotation failed; `TursoStorage` lacked transaction serialization; `Client::log_out` left cached DB/store/file data behind. Added shared live key, rollback, `tx_lock` + batched deletes + `VACUUM`, and full `wipe_all` + `Store::clear` + `clear_cache` on logout. | Fixed, high (`21a254a`) |
| `tgrs-engine` & `tgrs-tdlib` TL overflows, timed mute, reactions, `get_difference`, and `Client::join` deadlock | Photo area multiplication overflowed `i32`, fallback file IDs could negate `i32::MIN`, `pts + count` overflowed, timed mute didn't clear `silent` or check expiry `mute_until > unix_now()`, `Reaction::CUSTOM` diverged, `get_difference` dropped `other_updates`, `submit_password` skipped `finish_authorized_user`, `search_messages(limit == 0)` misbehaved, and `tgrs-tdlib` `Client::join` deadlocked while holding `auth_tx`. Fixed across both backends. | Fixed, high (`c91a9be`) |
| `tgrs-app` session & composer bugs | Clearing a media caption with empty text was blocked; `pending_replace_media` and `dismissed_reply_keyboard_msg` leaked across chat switches/logout; `Esc`/`Dismiss` cleared background selection/reply before closing a visible modal overlay; `SendAsPrompt` offered "Send as photo" for non-photos; `AuthStep::Password` trimmed spaces; `apply_suggestion` could slice mid-UTF-8; `day_label_in_zone` omitted the year; `last_own_text_message` picked stickers/captionless media; grouping subtracted timestamps without `abs_diff`. Fixed with regression tests. | Fixed, medium (`af2014c`) |
| `tgrs-ratatui` multi-key `todo!()`, EOF hang, exit stdout wipe, and popup overflow | `CoreWindow::handle_events` panicked with `todo!()` on `ActionBinding::Multiple`; `consume_until_single_action` spun forever on event-stream EOF and `.unwrap()`ed channel send; exit wrote `\x1b[2J\x1b[1;1H` to `stdout`; `popup_list::draw_lines` overflowed `u16` on wide titles/lines; `Explorer::new` failed if both home and CWD were unreadable. Fixed across `tgrs-ratatui` and `tgrs-ratatui-ui`. | Fixed, high (`935a8a2`) |
| GUI `Ctrl+Q`, `send_with_ctrl_enter`, duplicate code/quote blocks, GPUI IDs, and layout guards | `fx.quit` (`Ctrl+Q`/`Ctrl+W`) was ignored in `tgrs-rune` and `tgrs-xilem`; `[app] send_with_ctrl_enter` did not swap Enter/Ctrl+Enter across all 4 frontends; fenced code blocks and expandable blockquotes rendered twice (body text + card) in GUIs; GPUI `ElementId` math overflowed/collided on high IDs and duplicate sticker `file_id`s; GPUI splitter drag stuck on mouse release outside window; `SelectableText` sliced without UTF-8 boundary guards; Rune bubble/media/link-card widths could go negative or divide by zero. Fixed with synchronized `TextPress` byte offsets. | Fixed, high (`377e0c8`) |

### 3. Performance

| Area | Finding | Status |
| ---- | ------- | ------ |
| `tgrs-tdesktop-theme` alias chain resolution | Recursive palette alias resolution did $O(N^2)$ work (and risked stack overflow) on chained variable aliases. Replaced with an iterative memoized resolver. On a 4,000-node alias chain (release, median of 30 interleaved runs, `scripts/measure.py`): **1.584 s → 5.22 ms** (**−99.7%**, 303× faster), peak RSS **4.8 MB → 3.7 MB**. | Fixed, high (`7070441`) |
| `tgrs-engine`, `tgrs-app`, `tgrs-tdlib`, and GUI hot paths | `forward_messages` scanned full chat history instead of `load_messages_by_id`; `composer_autocomplete` locked `store.users()` on every keystroke before checking `detect_trigger`; `profile_vm` scanned the whole chat list instead of O(1) `store.chats().get`; TDLib `format_message_content` did $O(N^2)$ UTF-16→byte scans instead of a single O(N) table; Rune's `minithumbnails` `RefCell` cache never inserted; GPUI and Rune re-lexed `highlight_code` per line on every frame (replaced with `tgrs_core::syntax::split_spans_by_line`). | Fixed, medium (`87adf7b`) |
| CLI startup (`tgrs-ratatui --help`) | Interleaved release benchmark (`scripts/measure.py -n 30`, base `a72dc33` vs `e69b1aa`): **1.75 ms → 1.71 ms** (−2.0%), peak RSS **5.4 MB → 5.5 MB**. Unchanged. | OK |

Not measured: live network/scrolling GPU frame times (no live Telegram account or GPU compositor harness in this audit).

### 4. Security and robustness

| Area | Finding | Status |
| ---- | ------- | ------ |
| `tgrs-tdesktop-theme` ZIP/TOML/file hardening | Bounded `.tdesktop-palette` / `.tdesktop-theme` imports to regular files ≤ 16 MiB on `spawn_blocking`, hardened ZIP parsing/decompression bounds and TOML escaping, switched theme save to atomic write, and export to `unique_path` (no silent overwrite). | Fixed, high (`7070441`) |
| Platform URL schemes, filenames, and clipboard cap | `tgrs-windows::open_url` lacked scheme allowlist (`http`/`https`/`mailto`/`tel`/`tg`) and filename/URI hardening; `tgrs-linux` clipboard reads were unbounded. Added scheme validation, path-named errors, cross-platform Linux unit tests for `tgrs-windows` (5/5 passing), and `MAX_CLIPBOARD_BYTES = 64 MiB`. | Fixed, high (`34cb316`) |
| JXL decode, symlink loops, cache perms, `CopyImage`, FIFO, and `ffmpeg` | JXL decoder allocated before checking `SAMPLE_LIMIT`; `unique_path`/`save_to_dir` looped on dangling symlinks; cache dirs lacked `0700`/`0600` perms; `CopyImage` accepted arbitrary non-regular/oversized files (capped at 64 MiB); `theme::unusable` could open FIFOs; `ffmpeg` thumbnailing lacked `Stdio::null()`, 30 s timeout, and cache cap (128-file LRU). Hardened all six. | Fixed, high (`2e321cf`) |
| Terminal escape injection (`tgrs-ratatui`) | Untrusted remote strings (messages, authors, chat titles, pins, sponsored cards, window title, auth errors, pasted text) passed raw ANSI/OSC/CSI sequences and C0/C1 control characters to the terminal. Added `sanitize_terminal_text` / `sanitize_terminal_line` across all surfaces. | Fixed, high (`935a8a2`) |
| Secret `Debug` redaction | `AuthPrompt`, `AuthAnswer`, `AuthState`, `TelegramFile`, and `ProxyFile` derived `Debug`, risking leaking `api_hash`, proxy passwords/secrets, or auth codes/passwords. Replaced with redacting `Debug` impls + regression tests. | Fixed, medium (`af2014c`) |
| SQLite `-wal`/`-shm` & `.part` permissions | Enforced Unix `0600` on SQLite `-wal`/`-shm` sidecar files and `.part` download files on creation. | Fixed, low (`c527fb6`, `21a254a`) |
| Dependencies (`cargo deny`) | Removed stale `epaint_default_fonts` exception from `deny.toml` (`e69b1aa`); `cargo deny check` passes online (`advisories ok, bans ok, licenses ok, sources ok`) across all 18 crates. | OK |

### 5. Usability

| Area | Finding | Status |
| ---- | ------- | ------ |
| Unknown `config.toml` keys | Unknown keys/sections in `config.toml` were silently dropped or inconsistent with `theme.toml`. Per user decision, unknown keys and sections now **warn and skip** (naming the file and key/section), matching `docs/ARCHITECTURE.md` §3.3. | Fixed, medium (`af2014c`, `e69b1aa`) |
| CLI binary name & config exit code | `tgrs-xilem` CLI still reported `tgrs-gui` and all three GUIs exited with code `1` instead of `2` on invalid config. Renamed to `tgrs-xilem` and unified bad-config exit code to `ExitCode::from(2)`. | Fixed, low (`377e0c8`) |
| `ProfileQr` font & GPUI/Xilem shortcuts | `Overlay::ProfileQr` rendered Unicode half-block QR lines in proportional font (distorting scanners); Xilem `Ctrl+K` wasn't context-aware; GPUI composer didn't wire `Up`/`Down`/`Tab` for autocomplete. Added `DrawerVm::monospace_lines` across all 3 GUIs, context-aware `Ctrl+K` in Xilem, and autocomplete keys in GPUI. | Fixed, medium (`377e0c8`) |
| Unknown `from:` search sender | Searching `from:@unknown` silently ignored the filter. Now emits a status warning. | Fixed, low (`af2014c`) |

### 6. Code quality, tests and hygiene

| Area | Finding | Status |
| ---- | ------- | ------ |
| Coverage | **48.91% → 49.01%** of lines (27,292 / 55,802 → 27,341 / 55,786), **49.56% → 49.60%** regions, **47.51% → 47.87%** functions (`scripts/coverage.sh`), plus `tgrs-windows` unit tests now execute on Linux (5/5 passing). | OK |
| Inline `mod tests` modules | Three modules (`tgrs-app/src/settings`, `tgrs-tdlib/src/convert/message`, `tgrs-engine/src/transport/grammers`) kept inline `#[cfg(test)] mod tests { ... }` blocks violating `ARCHITECTURE.md` §1.3. Split into sibling `tests.rs` modules (0 inline `mod tests` remain). | Fixed, low (`88fdbc4`) |
| CI Codecov coverage matrix | `.github/workflows/test.yml` omitted `tgrs-assets`, `tgrs-i18n`, `tgrs-tdesktop-theme`, and `tgrs-client` from the Codecov matrix. Added all four. | Fixed, low (`e69b1aa`) |
| Full quality gates | `scripts/gates.sh` (`fmt`, `typos`, `crates`, `deny`, `clippy` ×3, `test` ×3, `doc`) passes across all 18 crates: minimal **865 passed** (4 ignored), default **901 passed** (5 ignored), full **913 passed** (6 ignored). | OK |
| Flaky tests | `scripts/stress.sh 20`: **20 × 22 binaries, 0 failures** (440 parallel binary runs). | OK |

### 7. Architecture and layers

| Area | Finding | Status |
| ---- | ------- | ------ |
| `tgrs-core` domain purity | `MediaFile::downloaded_path` called `Path::is_file()` and timestamp helpers called `ZonedDateTime::now()` / `TimeZone::system()`, violating `ARCHITECTURE.md` §1.1. Removed all filesystem IO and system-clock calls from `tgrs-core` and added `Clock::time_zone()` to `tgrs-app`. | Fixed, medium (`55afe45`) |
| `tgrs-tdesktop-theme` domain purity | `tgrs-tdesktop-theme` performed direct `std::fs` IO; moved file reading/writing to `tgrs-app` (`spawn_blocking`) and kept `tgrs-tdesktop-theme` pure bytes/strings (`import_tdesktop_bytes`). | Fixed, medium (`7070441`) |
| Crate rules | `scripts/check_crates.py`: all 18 crates follow `crates/README.md`. | OK |
| Docs consistency | Reconciled `docs/ARCHITECTURE.md` (§0 18 crates, §2 `crates/<name>/`, §3.3 warn-and-skip), `docs/COMPLIANCE.md` (4 frontends, 18 crates, removed local `/home/gigas/...` path), `docs/TELEGRAM_FEATURE_MATRIX.md`, `docs/USAGE.md`, `examples/theme.toml`, and 7 crate `README.md` files. | Fixed, low (`e69b1aa`) |
| Legacy `tgrs-ratatui` direct `Store` reads | `tgrs-ratatui` screens still read `Store` directly in 12 production modules alongside `Session`. | Accepted (user decision; tracked in `#79`, M6) |
| `tgrs-xilem` M4/M5 widget deltas (`#34`) | `tgrs-xilem` (3rd-class frontend) does not yet render rich M4/M5 widgets (code block cards, album mosaic, inline/reply keyboards, splitters), though it retains plain-text fallback for code blocks/quotes and received `Ctrl+Q`, `Ctrl+K`, `send_with_ctrl_enter`, monospace QR, and CLI fixes. | Accepted (user decision; tracked in `#34`) |

### 8. Left open

- **Unapplied major dependency upgrades (`fontique`, `usvg`)**: Both are pinned transitively to `xilem` (`masonry` 0.5). Upgrade when Xilem moves past 0.5.
- **App credentials & live Telegram verification**: Register production `api_id`/`api_hash` at `my.telegram.org` before release and verify live Telegram traffic (2FA, QR, CDN downloads, media, Windows runtime), none of which were exercised offline in this audit.
- **Accepted frontend debt**: Legacy `tgrs-ratatui` direct `Store` reads (`#79`, M6) and `tgrs-xilem` M4/M5 widget parity (`#34`, M2).

### 9. Re-running the audit

```sh
scripts/gates.sh
scripts/stress.sh 20
scripts/coverage.sh
cargo build --release -p tgrs-ratatui
scripts/measure.py -n 30 'base=<base>/target/release/tgrs-ratatui --help' 'after=target/release/tgrs-ratatui --help'
```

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
