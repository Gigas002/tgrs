# Audit

An audit of tgrs after the architecture refactor (2026-12-07, from `2d7a6bc`) in six parts:
bugs (§2), performance (§3), security and robustness (§4), usability (§5), code quality,
tests and project hygiene (§6), and architecture and layers (§7, against
docs/ARCHITECTURE.md and docs/CRATES.md). §8 lists what was left open, and §9 is the
checklist to re-run the audit.

Each finding says what was found, how serious it is, and what was done: **fixed** (with
the commit), **accepted** (with the reason), or **OK** (checked, nothing to do). Every fix
is its own commit, with a regression test that fails without it where one can be written.

Severity: **high** (a crash in normal use, data loss, a broken state, a security hole
reachable by normal input), **medium** (wrong behavior in a reachable case, an ignored
setting, a large waste of time or memory), **low** (hardening, polish, or needs an unusual
setup).

## 1. Method

Read what the refactor (milestone 1 of [PLAN.md](PLAN.md)) wrote or moved: tgrs-tui-ui, the
screens as state + view model + view, the message widget; and, across the workspace, every
`unwrap`/`expect` outside tests and everything printed outside ratatui. Findings were
reproduced with unit tests against the store and the view models. Never touched: a real
Telegram account (the tests run on fixtures, never TDLib's network). Gates at the three
feature levels (664, 683 and 683 tests), clippy, `cargo deny check`, typos, coverage.

## 2. Bugs

| Area | Finding | Status |
| ---- | ------- | ------ |
| Chat header | A private chat's title read "Last seen LastWeek", "Last seen LastMonth " (TDLib's variant names, a stray space) and "Empty" for an unknown status. It uses the profile's wording: "Last seen within a week". | Fixed, low (469691d) |
| Chat search | The search bar's cursor stood at the typed text's length in bytes: past the end after Cyrillic or CJK text. It uses the width in columns. | Fixed, low (4b54354) |

## 3. Performance

Not measured: tgrs does its work after logging in to Telegram, and this audit used no
account. The refactor moved code between crates and screens without changing what runs
per frame; its goldens matched frame for frame (PLAN.md, 1.5).

## 4. Security and robustness

| Area | Finding | Status |
| ---- | ------- | ------ |
| Terminal escapes | Messages, names and captions reach the terminal only through ratatui, whose buffer drops control characters (checked with a probe drawing `ESC ]0;…BEL` and `ESC [2J`). | OK |
| Login prompts | Before the TUI starts, the login link and TDLib's error messages are printed as they come. They come from Telegram's servers, not from other users. | Accepted |
| Panics | The `unwrap`s left outside tests are on the action channel, which lives as long as the app, and on map entries the app inserts at start-up: internal invariants, not input. | OK |
| File explorer | It starts in the home directory, or the working directory if home can't be read, and panics if neither can. | Accepted, low: tgrs can't send files then anyway |
| Dependencies | `cargo deny check` passes (part of the gates). | OK |

## 5. Usability

The two fixes in §2 are what this pass found.

## 6. Code quality, tests and hygiene

| Area | Finding | Status |
| ---- | ------- | ------ |
| Coverage | 67.38 % of lines (`scripts/coverage.sh` with the system's LLVM tools). | OK |
| Gates | fmt, typos, crates, deny, clippy and tests at three levels, docs: pass on every commit. | OK |
| Flaky tests | `scripts/stress.sh 20`: 20 × 5 binaries, 0 failures. CI still ran the tests with `--test-threads=1`, kept from the old CI; it runs them in parallel now. | Fixed (f7f8851) |

## 7. Architecture and layers

| Area | Finding | Status |
| ---- | ------- | ------ |
| Crate rules | `scripts/check_crates.py`: the 3 crates follow docs/CRATES.md. | OK |
| UI | Every screen is state + view model + view (PLAN.md, 1.5); the views read only their view models. | OK |
| Docs | ARCHITECTURE.md said CI keeps `--test-threads=1`; updated with the CI change. | Fixed (f7f8851) |

## 8. Left open

Nothing for the owner to decide.

## 9. Re-running the audit

```sh
scripts/gates.sh
scripts/stress.sh 20
LLVM_COV=/usr/bin/llvm-cov LLVM_PROFDATA=/usr/bin/llvm-profdata scripts/coverage.sh
```
