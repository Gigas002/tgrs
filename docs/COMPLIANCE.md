# Telegram API & MTProto Security Compliance

This document tracks every requirement from the
[Telegram API Terms of Service](https://core.telegram.org/api/terms),
[Content Licensing & AI Scraping Terms](https://telegram.org/tos/content-licensing), and
[MTProto Security Guidelines](https://core.telegram.org/mtproto/security_guidelines),
with its current implementation status across both the TDLib backend and the planned
`tgrs-engine` (grammers) backend.

Status legend:
- **Compliant** — implemented and verified in code/tests.
- **Pending manual** — requires manual action by the maintainer before release.
- **Planned (`tgrs-engine`)** — applies to the native MTProto backend (`grammers` + `tgrs-engine`), tracked through Phases 3–7.

---

## 1. Telegram API Terms of Service

| Rule | Requirement | TDLib backend | `tgrs-engine` | Where / Notes |
| ---- | ----------- | ------------- | ------------- | ------------- |
| **1.1 App credentials** | Register a dedicated `api_id` and `api_hash` at [my.telegram.org](https://my.telegram.org); do not ship another app's example credentials in releases. | **Pending manual** | **Pending manual** | `crates/tgrs-app/src/settings/mod.rs` still holds TDLib example `94575` until the maintainer registers an app at `my.telegram.org`. Config override (`telegram.api_id` / `telegram.api_hash`) is kept. |
| **1.2 No spam or abusive automation** | Interactive client only; no unsolicited bulk messaging, scraping, or spam automation. | **Compliant** | **Compliant** | All message sends require explicit user action in the interactive UI (`tgrs-app::session`). |
| **1.3 Rate limits & flood waits** | Respect server `FLOOD_WAIT` and rate limits; do not retry aggressively. | **Compliant** | **Planned (`tgrs-engine`)** | TDLib enforces flood waits internally. `tgrs-engine` will route all requests through one flood-wait-respecting scheduler. |
| **1.4 Online & typing status** | Do not provide client-side options to hide online status or suppress typing indicators; respect Telegram's own privacy settings. | **Compliant** | **Compliant** | Removed `[privacy] appear_online` and `send_typing`. `Connection::sign_in` always marks the client online; `Backend::typing` always reports typing when active. Telegram's server-side privacy settings remain available (leader `P`). |
| **1.5 Accurate client metadata** | Send accurate `device_model`, `system_version`, `app_version`, and `system_language_code`. | **Compliant** | **Planned (`tgrs-engine`)** | `crates/tgrs-app/src/settings/mod.rs` populates real OS/host metadata (`device_model`, `system_version`, package version). |
| **2.1 Unofficial client disclosure** | Clearly state in documentation and UI that the app is an unofficial client using the Telegram API. | **Compliant** | **Compliant** | Stated in `README.md` and rendered on the sign-in screen of all five frontends (`AuthVm::notice` and `StdinAuthenticator`). |
| **2.2 No Telegram logo or trademark misuse** | Do not use Telegram's logo or imply official endorsement. | **Compliant** | **Compliant** | Verified `assets/icons/` contains only generic UI icons; no Telegram logo is bundled or rendered. |
| **2.3 Account recovery contact** | Document `recover@telegram.org` for users facing account/login recovery issues. | **Compliant** | **Compliant** | Documented in `README.md` and shown on all five sign-in screens (`assets/locales/en/session.ftl`, `assets/locales/en/cli.ftl`). |
| **3.1 Content protection & restrictions** | Honor chat/channel forwarding, saving, and restriction flags from Telegram. | **Compliant** | **Planned (`tgrs-engine`)** | TDLib enforces protected-content rules; `tgrs-engine` will enforce `noforwards` and restriction reasons. |
| **3.2 Channel & bot rules** | Follow Telegram rules for channels, bots, and inline queries. | **Compliant** | **Planned (`tgrs-engine`)** | Standard bot/inline query APIs used without circumvention. |
| **3.3 Official sponsored messages** | Display official Telegram sponsored messages in public channels, report views/clicks, and provide disclosure. | **Compliant** (default feature) | **Planned (`tgrs-engine`)** | Implemented behind default-on Cargo feature `sponsored-messages` across `tgrs-tdlib`, `tgrs-app`, and all five frontends. Disabling `sponsored-messages` does **not** meet terms §3.3 (documented in `README.md`). |
| **4.1 User privacy & data handling** | Keep user data local; no unauthorized third-party collection, telemetry, or sharing. | **Compliant** | **Compliant** | Purely local client; connects only to Telegram servers (and optional user-configured proxy). Zero analytics or telemetry. |
| **4.2 Content licensing & AI scraping** | Do not scrape Telegram content or use user/channel messages to train AI models ([content-licensing](https://telegram.org/tos/content-licensing)). | **Compliant** | **Compliant** | No scraping, bulk export pipelines, or AI training/ingestion features exist. |
| **5.1 Account security & sessions** | Support 2FA (cloud password), QR login, active session listing/termination, and unconfirmed sign-in alerts. | **Compliant** | **Planned (`tgrs-engine`)** | Supported across `tgrs-app::session` and all five frontends (`Sessions` drawer, `NewSignIn` alert, QR + 2FA auth). |

---

## 2. MTProto Security Guidelines

For the TDLib backend, MTProto transport and cryptography are handled inside upstream TDLib.
For the native `grammers` + `tgrs-engine` backend, every rule below is enforced in our own
`grammers` repository and verified in Phase 4 & Phase 7 audits:

| Rule | Guideline | TDLib backend | `grammers` / `tgrs-engine` | Where / Notes |
| ---- | --------- | ------------- | -------------------------- | ------------- |
| **S1. Auth key generation (DH)** | Verify `p` is a safe 2048-bit prime (`p` and `(p-1)/2` prime, `2^{2047} < p < 2^{2048}`), validate `g`, verify `2^{2048-64} < g_a, g_b < p - 2^{2048-64}`, verify `nonce`, `server_nonce`, `new_nonce_hash1`, and RSA public-key fingerprints. | Handled by TDLib | **Planned (`tgrs-engine`)** | Phase 4 replaces `num-bigint`/`glass_pumpkin` with `crypto-bigint` + `zeroize` with full vector & negative tests; Phase 7 requires external crypto review. |
| **S2. 2FA SRP verification** | Validate SRP parameters `p`, `g`, `g_b`, `srp_id`, compute `M1` with constant-time modular exponentiation, and wipe password/derived secrets from memory. | Handled by TDLib | **Planned (`tgrs-engine`)** | Phase 4 `crypto-bigint` + `zeroize` in `grammers-crypto` SRP implementation. |
| **S3. MTProto 2.0 message checks** | Verify `auth_key_id`, `msg_key` (SHA-256 over `auth_key[96..128] || plaintext`), AES-IGE padding length `12..=1024`, `session_id`, `salt`, `msg_id` parity/time-window/monotonicity, and `seqno` ordering. | Handled by TDLib | **Planned (`tgrs-engine`)** | Tested in Phase 4 (`grammers-mtproto` + `grammers-mtsender`) and audited in Phase 7. |
| **S4. Local secret & key storage** | Encrypt local session/auth key material with a key stored in the OS keychain (Secret Service); never log secrets or print them in `Debug`. | **Compliant** | **Planned (`tgrs-engine`)** | TDLib DB key stored via `tgrs-app::credentials::Keychain`; `TdParams::fmt` redacts `api_hash`, DB key, and proxy credentials. `tgrs-engine` will encrypt auth keys using the same keychain key. |
| **S5. Untrusted data parsing** | No panics or unbounded allocations on malformed TL payloads, network frames, or media metadata; `#![forbid(unsafe_code)]`. | **Compliant** (`tgrs` workspace) | **Planned (`tgrs-engine`)** | `tgrs` workspace sets `unsafe_code = "forbid"`. Phase 3 brings `grammers` under `forbid(unsafe_code)` and Phase 4 replaces panics (including CDN redirects) with typed errors. |
| **S6. CDN file hash verification** | Verify SHA-256 file hashes on CDN downloads and return errors rather than panicking on CDN redirects. | Handled by TDLib | **Planned (`tgrs-engine`)** | Phase 4 removes CDN redirect panic in `grammers` and returns an error. |
| **S7. Test servers / spare account** | Perform all protocol development against Telegram test DCs or a dedicated spare account, never a personal main account. | **Compliant** (`use_test_dc`) | **Planned (`tgrs-engine`)** | `telegram.use_test_dc` config option supported; replay tests use sanitized fixtures without live network. |

---

## 3. Audit Checklist Before Release (Phase 7)

Before shipping a release with `grammers` as the default backend:
1. Re-check every row above against the live Telegram API Terms of Service as they read that day.
2. Replace `DEFAULT_API_ID` / `DEFAULT_API_HASH` with the registered `tgrs` credentials from `my.telegram.org`.
3. Confirm an external reviewer has audited `grammers-crypto` (`crypto-bigint`, DH, RSA, SRP, AES-IGE, `zeroize`).
4. Verify sponsored messages, unofficial notice, `recover@telegram.org`, and online/typing behavior in the running app across all five frontends.
5. Record all audit findings and fixes in `docs/AUDIT.md` (both `tgrs` and `grammers`).
