# Plan: tgrs Architecture Rework & 3-Way UI Overhaul

## Goal

Rework `tgrs` into a clean 9-crate layered workspace under `crates/` (`tgrs-core`,
`tgrs-tdlib`, `tgrs-app`, three toolkit design systems `tgrs-ratatui-ui`,
`tgrs-xilem-ui`, `tgrs-gpui-ui`, and three binaries `tgrs-ratatui`, `tgrs-xilem`,
`tgrs-gpui`), break all monolithic UI blobs into atomic per-component directory modules
and modular `screens/` + `widgets/`, and bring all three frontends to Telegram
Desktop-inspired UX and feature parity (within terminal limits for Ratatui). Done when
all milestones pass `scripts/gates.sh` and `scripts/stress.sh 20`.

## Decisions

Asked (the user, 2026-12-17, QA selector):
- Crates move under `crates/<name>/` with `crates/README.md` (superseding `docs/CRATES.md`).
- 9 crates with one shared `tgrs-app`; `tgrs-tdlib` is strictly a conversion and client
  adapter layer around `tdlib-rs`, not a replacement for it.
- Binary names match crate names: `tgrs-ratatui`, `tgrs-xilem`, `tgrs-gpui`.
- Granular, cherry-pickable commits; run full `scripts/gates.sh` at major milestones.

## Architecture

| Crate | Layer | Owns |
| ----- | ----- | ---- |
| `tgrs-core` | Domain | Pure domain model (`model/`), in-memory `store/`, rules, ports; no `tdlib-rs`, no `serde_json`, no IO |
| `tgrs-tdlib` | Backend adapter | Conversion layer (`convert/`) and TDLib client (`client/`) wrapping `tdlib-rs` |
| `tgrs-app` | Application & services | Shared config, settings, logger, XDG paths, keychain, portals, notifications, JXL photo conversion, attachments, shared GUI/session bridge & demo fixture |
| `tgrs-ratatui-ui` | Design system (Ratatui) | Terminal `tokens/`, `atoms/<name>/`, `molecules/<name>/`, image previews, file explorer; zero workspace deps |
| `tgrs-xilem-ui` | Design system (Xilem) | Xilem/Masonry `tokens/<name>/`, `atoms/<name>/`, `molecules/<name>/`, `icons/`; zero workspace deps |
| `tgrs-gpui-ui` | Design system (GPUI) | GPUI `tokens/<name>/`, `atoms/<name>/`, `molecules/<name>/`, `icons/`; zero workspace deps |
| `tgrs-ratatui` | Frontend (TUI) | Ratatui binary: CLI, keymap, TUI theme adapter, `$EDITOR`, app loop, `screens/`, `widgets/` |
| `tgrs-xilem` | Frontend (Xilem) | Xilem binary: CLI, state, `screens/`, `widgets/`, event wiring |
| `tgrs-gpui` | Frontend (GPUI) | GPUI binary: CLI, state, `screens/`, `widgets/`, event wiring |

## Milestones and steps

### M1. Workspace layout, crate renames, and `libtgrs` split

- [ ] 1.1 Move existing 7 crates under `crates/`, rename `tgrs` -> `tgrs-ratatui`,
      `tgrs-tui-ui` -> `tgrs-ratatui-ui`, `tgrs-gui-ui` -> `tgrs-xilem-ui`,
      `tgrs-gui` -> `tgrs-xilem`, and move `docs/CRATES.md` -> `crates/README.md`.
- [ ] 1.2 Split `libtgrs` into `tgrs-core` (pure domain model & store, zero `tdlib-rs`)
      and `tgrs-tdlib` (`tdlib-rs` conversion & client adapter layer); remove `libtgrs`.
- [ ] 1.3 Run `scripts/gates.sh` across all levels and update docs/CI paths.

### M2. Shared session layer & modular design systems / frontends

- [ ] 2.1 Deduplicate shared GUI bridge/session commands, events, snapshots, and demo
      fixture into `tgrs-app` (`bridge/` and `demo/`), removing duplicates from
      `tgrs-xilem` and `tgrs-gpui`.
- [ ] 2.2 Modularize `tgrs-xilem-ui` into per-component directory modules (`tokens/<x>/`,
      `atoms/<x>/`, `molecules/<x>/`, `icons/`, `max_width/`, `classes/`) with sibling
      `tests.rs`.
- [ ] 2.3 Modularize `tgrs-xilem` into `cli/`, `state/`, `screens/<name>/`, `widgets/<name>/`
      with sibling `tests.rs` (breaking up `views/mod.rs` and `views/overlays.rs`).
- [ ] 2.4 Create `tgrs-gpui-ui` design system crate (`tokens/<x>/`, `atoms/<x>/`,
      `molecules/<x>/`, `icons/`) with sibling `tests.rs` and zero workspace deps.
- [ ] 2.5 Modularize `tgrs-gpui` into directory modules (`cli/`, `state/`, `input/`,
      `screens/<name>/`, `widgets/<name>/`) breaking up the 4,122-line `app.rs` monolith.
- [ ] 2.6 Audit and polish `tgrs-ratatui-ui` atoms/molecules so every component is its
      own clean folder module.
- [ ] 2.7 Run `scripts/gates.sh` across all levels.

### M3. Telegram Desktop UX overhaul & 3-way feature parity

- [ ] 3.1 Audit feature matrix across `tgrs-ratatui`, `tgrs-xilem`, and `tgrs-gpui` and
      close parity gaps (chat folders/tabs, right info drawer, shared media, reactions,
      inline bots, pinned messages, replies/forwards, stickers, search, downloads,
      privacy/notifications/sessions/storage/profile-edit/moderation).
- [ ] 3.2 Overhaul `tgrs-gpui-ui` + `tgrs-gpui` visual polish (Telegram Desktop layout:
      folder rail, clean sidebar with avatars/unread badges/drafts, grouped message
      bubbles with tails/timestamps/read ticks/reactions/reply quotes, rich composer,
      floating context menus, right-hand chat info drawer).
- [ ] 3.3 Overhaul `tgrs-xilem-ui` + `tgrs-xilem` visual polish and UX to match the same
      Telegram Desktop layout and feature set.
- [ ] 3.4 Verify `tgrs-ratatui` feature parity (adding any missing non-GUI-only features
      such as chat folders / inline bot queries / shared media filter if missing) and
      clean up docs, README, CHANGELOG.
- [ ] 3.5 Final verification: `scripts/gates.sh`, `scripts/stress.sh 20`, and demo/CLI
      smoke tests in isolated temp dirs.

## Progress

- 2026-12-17: Plan created on branch `refactor/architecture-rework`.
