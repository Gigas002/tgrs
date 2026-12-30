# Telegram API & MTProto Security Compliance

This document tracks every requirement from the
[Telegram API Terms of Service](https://core.telegram.org/api/terms),
[Content Licensing & AI Scraping Terms](https://telegram.org/tos/content-licensing), and
[MTProto Security Guidelines](https://core.telegram.org/mtproto/security_guidelines),
with its current implementation status across both the TDLib backend (`tgrs-tdlib`) and the
native Rust backend engine (`tgrs-engine` + `grammers`).

Status legend:
- **Compliant** — implemented and verified in code/tests.
- **Compliant (solo-reviewed)** — implemented and verified in our independent `grammers` repository (`https://github.com/Gigas002/grammers`) on audited RustCrypto primitives (`crypto-bigint`, `aes`, `sha2`, `zeroize`) without a third-party audit.
- **Open** — not met yet; what is missing is in the notes.
- **Pending manual** — requires manual action by the maintainer before release.

---

## 1. Telegram API Terms of Service

| Rule | Requirement | TDLib backend | `tgrs-engine` | Where / Notes |
| ---- | ----------- | ------------- | ------------- | ------------- |
| **1.1 App credentials** | Register a dedicated `api_id` and `api_hash` at [my.telegram.org](https://my.telegram.org); do not ship another app's example credentials in releases. | **Pending manual** | **Pending manual** | `crates/tgrs-app/src/settings/mod.rs` still holds TDLib example `94575` until the maintainer registers an app at `my.telegram.org`. Config override (`telegram.api_id` / `telegram.api_hash`) is kept. |
| **1.2 No spam or abusive automation** | Interactive client only; no unsolicited bulk messaging, scraping, or spam automation. | **Compliant** | **Compliant** | All message sends require explicit user action in the interactive UI (`tgrs-app::session`). |
| **1.3 Rate limits & flood waits** | Respect server `FLOOD_WAIT` and rate limits; do not retry aggressively. | **Compliant** | **Compliant** | TDLib enforces flood waits internally. `tgrs-engine` routes every request through one `RequestScheduler` (`crates/tgrs-engine/src/scheduler/mod.rs`) handling `FLOOD_WAIT_X`, `FLOOD_PREMIUM_WAIT_X`, `SLOWMODE_WAIT_X`, and active cooldowns. |
| **1.4 Online & typing status** | Do not provide client-side options to hide online status or suppress typing indicators; respect Telegram's own privacy settings. | **Compliant** | **Compliant** | Removed `[privacy] appear_online` and `send_typing` (`b5e8672`). Both backends always send online/offline and typing indicators; Telegram's server-side privacy settings remain available (leader `P`). |
| **1.4 Read status & self-destructing content** | Don't tamper with the read status of messages, nor keep self-destructing content from disappearing. | **Compliant** | **Compliant** | Both backends report messages as read when their chat is open. TDLib deletes self-destructing media itself. `tgrs-engine` never loads it: the message says to open it on the phone (`transport/grammers/mod.rs`). It removes deleted messages, and those whose auto-delete timer ran out, with their files (`updates`): from Telegram's updates, by a timer of its own, and when a page of history no longer has them. |
| **1.5 Accurate client metadata** | Send accurate `device_model`, `system_version`, `app_version`, and `system_language_code`. | **Compliant** | **Compliant** | `crates/tgrs-app/src/settings/mod.rs` populates real OS/host metadata in `ClientParams` shared by both `tgrs-tdlib` and `tgrs-engine`. |
| **2.1 Unofficial client disclosure** | Clearly state in documentation and UI that the app is an unofficial client using the Telegram API. | **Compliant** | **Compliant** | Stated in `README.md` and rendered on the sign-in screen of all four frontends (`AuthVm::notice` and `StdinAuthenticator`, `4f464b2`). |
| **2.2 No Telegram logo or trademark misuse** | Do not use Telegram's logo or imply official endorsement. | **Compliant** | **Compliant** | Verified `assets/icons/` contains only generic UI icons; no Telegram logo is bundled or rendered. |
| **2.3 Account recovery contact** | Document `recover@telegram.org` for users facing account/login recovery issues. | **Compliant** | **Compliant** | Documented in `README.md` and shown on all four sign-in screens (`assets/locales/en/session.ftl`, `assets/locales/en/cli.ftl`). |
| **3.1 Content protection & restrictions** | Honor chat/channel forwarding, saving, and restriction flags from Telegram. | **Compliant** | **Compliant** | TDLib enforces protected-content rules; `tgrs-engine` checks `can_be_forwarded()` before forwarding and returns `CHAT_FORWARDS_RESTRICTED` (`263cfe5`). |
| **3.2 Channel & bot rules** | Follow Telegram rules for channels, bots, and inline queries. | **Compliant** | **Compliant** | Standard bot/inline query APIs used without circumvention across `tgrs-client`, `tgrs-tdlib`, and `tgrs-engine`. |
| **3.3 Official sponsored messages** | Display official Telegram sponsored messages in public channels, report views/clicks, and provide disclosure. | **Compliant** (default feature) | **Compliant** (default feature) | Implemented behind default-on Cargo feature `sponsored-messages` across `tgrs-tdlib`, `tgrs-engine`, `tgrs-client`, `tgrs-app`, and all four frontends (`977379e`, `ba33472`). Disabling `sponsored-messages` does **not** meet terms §3.3 (documented in `README.md`). |
| **4.1 User privacy & data handling** | Keep user data local; no unauthorized third-party collection, telemetry, or sharing. | **Compliant** | **Compliant** | Purely local client; connects only to Telegram servers (and optional user-configured proxy). Zero analytics or telemetry. |
| **4.2 Content licensing & AI scraping** | Do not scrape Telegram content or use user/channel messages to train AI models ([content-licensing](https://telegram.org/tos/content-licensing)). | **Compliant** | **Compliant** | No scraping, bulk export pipelines, or AI training/ingestion features exist. |
| **5.1 Account security & sessions** | Support 2FA (cloud password), QR login, active session listing/termination, and unconfirmed sign-in alerts. | **Compliant** | **Compliant** | Supported across `tgrs-app::session`, `tgrs-tdlib`, `tgrs-engine` (`authorize`, active sessions, confirm/terminate, `NewSignIn`), and all four frontends. |

---

## 2. MTProto Security Guidelines

For the TDLib backend, MTProto transport and cryptography are handled inside upstream TDLib.
For the native `grammers` + `tgrs-engine` backend, local engine rules (`S4`, `S5`, `S7`) are
implemented and audited in `tgrs-engine`, and wire cryptography, MTProto framing, proxies,
and non-panicking frame validation (`S1`, `S2`, `S3`, `S5`, `S6`) are implemented and audited
in our independent `grammers` repository (`https://github.com/Gigas002/grammers`, see its
`docs/AUDIT.md`):

| Rule | Guideline | TDLib backend | `grammers` / `tgrs-engine` | Where / Notes |
| ---- | --------- | ------------- | -------------------------- | ------------- |
| **S1. Auth key generation (DH)** | Verify `p` is a safe 2048-bit prime (`p` and `(p-1)/2` prime, `2^{2047} < p < 2^{2048}`), validate `g`, verify `2^{2048-64} < g_a, g_b < p - 2^{2048-64}`, verify `nonce`, `server_nonce`, `new_nonce_hash1`, and RSA public-key fingerprints. | Handled by TDLib | **Compliant (solo-reviewed)** | Migrated `grammers-crypto` (`dh.rs`, `rsa/mod.rs`) and `grammers-mtproto` (`authentication/mod.rs`) from `num-bigint`/`glass_pumpkin` to `crypto-bigint 0.7` + `crypto-primes 0.7` (`Flavor::Safe`) + `zeroize` (`51725e7`) with production RSA vectors & negative handshake tests (`9a6cbda`). |
| **S2. 2FA SRP verification** | Validate SRP parameters `p`, `g`, `g_b`, `srp_id`, compute `M1` with constant-time modular exponentiation, and wipe password/derived secrets from memory. | Handled by TDLib | **Compliant (solo-reviewed)** | Constant-time `FixedMontyForm` + `Zeroizing` in `grammers-crypto/src/two_factor_auth/mod.rs` (`51725e7`). |
| **S3. MTProto 2.0 message checks** | Verify `auth_key_id`, `msg_key` (SHA-256 over `auth_key[96..128] || plaintext`), AES-IGE padding length `12..=1024`, `session_id`, `salt`, `msg_id` parity/time-window/monotonicity, and `seqno` ordering. | Handled by TDLib | **Compliant (solo-reviewed)** | Verified with negative `decrypt_data_v2` tests (`9a6cbda`) and non-panicking `DeserializeError::BadSessionId` / `UnexpectedConstructor` handling (`8bfcc05`). |
| **S4. Local secret & key storage** | Encrypt local session/auth key material with a key stored in the OS keychain (Secret Service); never log secrets or print them in `Debug`; restrict file permissions. | **Compliant** | **Compliant** | `tgrs-engine::keyring_crypto` seals auth keys (`dc_id` AAD) and all `engine.db` cached tables (`chats`, `users`, `topics`, `messages`, `send_queue`, per-table/per-row AAD, schema v3, across both `rusqlite` and `turso`) with `ChaCha20-Poly1305` (random 96-bit nonces, `Zeroizing` keys) (`f84e6a4`), with offline search decrypting in memory and key rotation vacuuming freed pages. `ClientParams`, `ProxyKind`, `AuthChallenge`, `EngineShared`, `SqliteStorage`, `TursoStorage`, `DcOption`, and `ServerAddr` redact secrets in `Debug` (`6009d16`, `f614ffb`, `8bfcc05`, `f84e6a4`). `engine.db`, `SqliteSession`, `TursoSession`, and cached files enforce Unix `0600`/`0700` permissions (`08c34f6`, `9c25112`). |
| **S5. Untrusted data parsing** | No panics or unbounded allocations on malformed TL payloads, network frames, or media metadata; `#![forbid(unsafe_code)]`. | **Compliant** (`tgrs` workspace) | **Compliant** | Both `tgrs` (18 crates) and `grammers` (8 crates) enforce `unsafe_code = "forbid"`. `tgrs-engine` enforces `MAX_DOWNLOAD_BYTES` (4 GiB) (`08c34f6`); `grammers` returns typed errors instead of panicking on `File::CdnRedirect`, `Obfuscated::unpack` truncation, `future_salt`, `msg_copy`, and mismatched `session_id` (`f614ffb`, `8bfcc05`). |
| **S6. CDN file hash verification** | Verify SHA-256 file hashes on CDN downloads and return errors rather than panicking on CDN redirects. | Handled by TDLib | **Compliant** | `grammers-client/src/client/files.rs` (`f614ffb`) and `GrammersTransport::download_file_chunk` (`c28271e`) return typed `Unsupported` / `CDN_REDIRECT_UNSUPPORTED` errors when `cdn_supported = false` instead of panicking. |
| **S7. Test servers / spare account** | Perform all protocol development against Telegram test DCs or a dedicated spare account, never a personal main account. | **Compliant** (`use_test_dc`) | **Compliant** (`use_test_dc` + replay) | `telegram.use_test_dc` seeds official test DC 1–3 endpoints in `EngineSessionAdapter`; `tgrs-engine::replay` runs sanitized JSONL transcripts without live network or PII (`e0d8649`). |

---

## 3. Audit Checklist for `grammers` as the Default Backend

`grammers` is the default since 2026-12-27; the user decided to switch with the points below
that aren't struck out still open:
1. ~~Clone and refactor our independent `grammers` repository (Phases 3–4) and implement `tgrs_engine::transport::MtprotoTransport` on it.~~ **Done** (`grammers` `109087a`, `tgrs` `c28271e`).
2. ~~Re-check every row above against the live Telegram API Terms of Service as they read that day.~~ **Done** (2026-12-27; found the open row on self-destructing content, fixed on 2026-12-28 and tested with simulated updates only: point 4).
3. Configure your registered `api_id` / `api_hash` in `~/.config/tgrs/config.toml` (keep `api_hash` out of public git commits) and decide release packaging strategy for `DEFAULT_API_ID` / `DEFAULT_API_HASH`.
4. Run the live Telegram test-DC compliance harness (`crates/tgrs-engine/tests/live_test_dc.rs`, `b15833c`) using `use_test_dc = true` and a synthetic test-DC phone number (`+999662XXXX`, login code `22222` — no real phone number or main account needed), plus manual UI checks for 2FA, QR, media upload/download, proxies, reconnects, and self-destructing/auto-delete content:
   ```sh
   TGRS_TEST_DC_API_ID=<id> TGRS_TEST_DC_API_HASH=<hash> TGRS_TEST_DC_PHONE=+9996624242 \
     cargo test -p tgrs-engine --test live_test_dc -- --ignored --nocapture
   ```
5. ~~Run `cargo deny check` online (including the RustSec advisory database)~~ **Done** (`advisories ok, bans ok, licenses ok, sources ok` on both `tgrs` and `grammers`).
