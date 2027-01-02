# Decisions

Why tgrs is the way it is. One entry per decision: dependencies above all
(ARCHITECTURE.md §10.2), but also layouts, formats and trade-offs a newcomer would
question. Newest last. When a decision is reversed, add a new entry and point the old one
to it; don't delete history.

Format:

```markdown
## <YYYY-MM-DD> <short title>

**Decision**: <what>. **Why**: <the reason, the constraint>. **Alternatives**: <what else
was considered, and why not>. **Cost**: <weight, binary size, lock-in>, if any.
```

---

## 2026-12-05 The target architecture, from the rust template

### Layers and crate rules

**Decision** (the user, through the QA selector): tgrs follows the rust template's layers
(ARCHITECTURE.md §1.1): `libtgrs` holds the domain and the use cases together (one
frontend shares them, so a separate use-case crate would add nothing yet); the look is the
design system `tgrs-tui-ui`. The crate rules are [CRATES.md](../crates/README.md), checked by the
template's `scripts/check_crates.py`; the crates stay at the repository root and keep
their names. **Why**: the frontends only read input and draw, so behaviour is the same
everywhere and tested without a UI; the compiler enforces the boundaries.
**Alternatives**: moving every crate into `crates/` (path churn for CI and packaging), a
use-case crate in every repository (busywork for one frontend). **Cost**: the refactor in
ARCHITECTURE.md §0.

### UI: design system, screens as state + view model + view

**Decision** (the user): the UI's look lives in its own design system crate (tokens, atoms,
molecules; plain values, no domain), and each screen is state, a pure view model and a pure
view; widgets are props and render (ARCHITECTURE.md §4.1). **Why**: what a screen says is
tested without a terminal, its layout from a view model built by hand; the look is set in
one place. **Alternatives**: a design-system module inside the frontend (nothing stops
domain types leaking in), draw functions reading state directly (every test through the
screen).

### Fakes at ports, no mock library

**Decision**: what tests can't use for real (time, input, a terminal, a service) sits behind
a port with a hand-written fake (ARCHITECTURE.md §7.7). **Why**: mocks pin how code works
inside and break on every refactor; fakes are asserted on results.

### Questions through the QA selector, up front

**Decision** (the user): agents ask every open question before a job, in the question
selector, each option with its pros and cons, the recommended one first (AGENTS.md rule
9); a point enters the docs only once agreed there (rule 12). **Why**: the user decides
what matters once, with the trade-offs in view, instead of finding a guess in the code.

### Dependabot: one grouped pull request

**Decision** (the user): dependabot groups every Cargo update, majors included, into one
weekly pull request, and every GitHub Actions update into another. **Why**: one pull
request a week to review, and the lockfile moves as a whole. **Alternatives**: majors in
pull requests of their own (more pull requests). **Cost**: a major that breaks the build
holds the whole group until it's fixed in that pull request.

## 2026-12-06 `unsafe` is denied, allowed only at TDLib's synchronous call

Reversed 2026-12-23: see "No `unsafe` at all".

**Decision**: the workspace sets `unsafe_code = "deny"`; `libtgrs::client::execute`, which
calls TDLib's `td_execute` (C) because tdlib-rs binds only the asynchronous calls, allows it
for that module. **Why**: that call has no safe binding, and `forbid` can't be allowed
anywhere. **Alternatives**: `forbid` (needs the call in another crate or in tdlib-rs).
**Cost**: an `allow` in a new place would also compile; review catches it.

## 2026-12-06 Clap's definitions stay undocumented where a doc would show in `--help`

**Decision**: `cli::Cli::command`, `cli::Command` and the variants of `config::LogLevel`
(a clap value) allow `missing_docs`; every other public item is documented. **Why**: clap
prints those doc comments in `--help`, and the refactor changes nothing a user sees.
**Alternatives**: documenting them (changes `--help`). **Cost**: a new clap item without a
doc comment isn't flagged there.

## 2026-12-06 The design system owns the theme's defaults; `theme.toml` stays in the frontend

**Decision**: `tgrs_tui_ui::tokens` holds the highlight groups and border surfaces (with
their `theme.toml` names), the built-in definitions, link inheritance and the border
defaults, and builds the `Theme`; `tgrs::settings::theme` reads `theme.toml` (colours,
`"none"`, modifiers) and lays its overrides over the defaults. **Why**: the look is set in
one place, the design system, and the design system reads no file. **Alternatives**: the
whole theme in the frontend (the design system would take every style as an argument).
**Cost**: the group names are part of the design system's API.

## 2026-12-06 `image` is allowed in the design system

**Decision**: `tgrs-tui-ui` may depend on `image` (CRATES.md), behind its `image` feature,
which tgrs's `media-preview` turns on. **Why**: the table already gives the image previews
to the design system, and ratatui-image takes only an `image::DynamicImage`; the row left
`image` out. **Alternatives**: previews in the frontend (needs `ratatui-image` there,
against the table). **Cost**: none; tgrs still decodes the images.

## 2026-12-06 The file explorer's keys cross as plain values

**Decision**: `tgrs_tui_ui::molecules::explorer` takes its own `Key`s; tgrs maps the
terminal's keys to them exactly as ratatui-explorer's crossterm mapping did (`j`/`k`, the
arrows, `h`/`l`, Backspace, Enter, Home/End, PageUp/PageDown, Ctrl+H for hidden files), and
ratatui-explorer is built without its crossterm feature. **Why**: crossterm is the
frontend's; the design system knows no terminal input. **Cost**: a key ratatui-explorer
adds later isn't picked up until the mapping is.

## 2026-12-06 The UI's clock lives in the app context

**Decision**: the app context holds a `Clock` (the system's, or a `ManualClock` in tests);
components read the time from it (`AppContext::now`) instead of the system. **Why**: every
component already gets the context, so the clock reaches them without changing the
`Component` trait's thirty implementations; tests move the time by hand. **Alternatives**:
the time passed into `update` and `draw` (every component's signature changes; the screens
split, step 1.5, can still do it). **Cost**: a component could still call
`Instant::now()`; the clock's tests and review catch it.

## 2026-12-06 A list popup's view model is the popup list's props

**Decision**: the screens that are one popup list (blocked list, chat and message actions,
downloads, notification settings, picker, privacy, send-as, sessions, storage) build
`tgrs_tui_ui::molecules::popup_list::Props` as their view model, and their view renders
it. Labels that carry a highlight group's style (a muted reason, a warning) get it from
the `Theme` passed to `build`. **Why**: the popup list already takes plain values; a
struct per screen that only copies them would add code and nothing else. The theme is a
value built at start-up, so `build` stays pure. **Alternatives**: a view model per
screen naming the highlight group of each span, resolved in the view (more types, and
the same output). **Cost**: these view models depend on the design system's types.

## 2026-12-17 Workspace split, crate renames, and `crates/` layout

**Decision** (the user, through the QA selector; supersedes the 2026-12-05 root-layout
and single-`libtgrs` decision):
1. Move all workspace crates under `crates/<name>/` and move `docs/CRATES.md` to
   `crates/README.md`, matching the `way*` repositories and `rust-template`.
2. Split `libtgrs` into `tgrs-core` (pure domain model, in-memory store, rules, ports;
   zero `tdlib-rs` or IO dependencies) and `tgrs-tdlib` (a conversion and client adapter
   layer wrapping `tdlib-rs`, not a replacement for `tdlib-rs`).
3. Keep `tgrs-app` as the single shared application layer for all three frontends
   (config, settings, logger, desktop services, shared session/bridge, and demo mode).
4. Rename all frontend binaries and design systems by toolkit, with binary names matching
   crate names: `tgrs-ratatui` + `tgrs-ratatui-ui`, `tgrs-xilem` + `tgrs-xilem-ui`,
   `tgrs-gpui` + `tgrs-gpui-ui`.
5. Structure every design system with per-component directory modules (`tokens/<name>/`,
   `atoms/<name>/`, `molecules/<name>/`, each with `mod.rs` + `tests.rs`) and every
   frontend with modular `screens/<name>/` and `widgets/<name>/`.
**Why**: three frontends now share the project, `libtgrs` coupled pure domain types to
TDLib, `tgrs-gui` and `tgrs-gpui` duplicated bridge/demo logic and accumulated monolithic
view files, and `tgrs-gpui` lacked a design system crate.
**Alternatives**: keeping crates at the repo root (clutters root with 9 crates), adding a
10th `tgrs-gui-app` crate (extra indirection for shared session logic), keeping `tgrs` as
the Ratatui binary name (crate/binary mismatch).
**Cost**: one-time breaking rename of crate and binary names and path updates across
manifests, CI, and docs.

## 2026-12-17 No in-app media viewer across any frontend (XDG Desktop Portal `ashpd` only)

**Decision** (the user): neither `tgrs-gpui`, `tgrs-xilem`, nor `tgrs-ratatui` implements
an in-app media lightbox, photo viewer, video player, or audio player. Lightweight inline
thumbnails/previews remain in the chat timeline and Shared Media grid; opening, viewing,
and saving media strictly delegate to the desktop environment via `ashpd` (XDG Desktop
Portal `OpenURI` / `FileChooser` / `app.download_dir`).
**Why**: avoids heavy codec/player/lightbox complexity and RAM bloat while respecting the
user's preferred Linux media applications and Wayland sandbox portals.
**Alternatives**: building a custom lightbox/zoom/playback stack inside GPUI and Xilem.
**Cost**: clicking a photo or video opens the external system viewer rather than an in-app
overlay.

## 2026-12-21 Quick gate per commit, all gates before a push

**Decision**: every commit passes `scripts/gates.sh quick` (formatting, clippy and tests at
the default level); the full `scripts/gates.sh` runs once, before a push and before an
agent reports a job done (AGENTS.md rule 1, ARCHITECTURE.md §11). **Why**: the full run
builds clippy and the tests three times, too slow for small commits; the quick gate still
keeps each commit building and passing its tests, so commits can be cherry-picked and
bisected. **Alternatives**: the full gates on every commit (slow, and it pushes towards
bigger commits); only `cargo check` and fmt per commit (a commit with a failing test can
land). **Cost**: a failure at another feature level, in the docs or in `cargo deny` shows
up at the end of a job instead of at the commit that caused it.

## 2026-12-21 `cargo update` at the start of every job

**Decision**: every job starts with `cargo update`; a changed `Cargo.lock` passes the quick
gate and is committed on its own, `chore: bump deps`, before any other change (AGENTS.md
rule 7, WORKFLOW.md phase 0). **Why**: the work is built and tested against current
dependencies, and the bump can be cherry-picked or reverted apart from the work.
**Alternatives**: updating once before a push (the work was tested against stale
dependencies; a break shows up late); folding the lock into the first change (unrelated
churn in that commit). **Cost**: one more commit in most jobs.

## 2026-12-21 Manual upgrades weighed, never silent

**Decision**: after `cargo update`, agents check what it could not apply (new majors) and
new APIs of updated crates; each that would improve the project goes to the user in the QA
selector with its pros, cons and price, and is done only if picked (AGENTS.md rule 7,
WORKFLOW.md phase 0). **Why**: a major upgrade can remove code or speed things up, but it
can also break an interface or raise the MSRV; the user decides with the trade-off in
front of them. **Alternatives**: waiting for dependabot's weekly pull request (no
assessment of what the upgrade buys); upgrading majors without asking (surprise breakage).
**Cost**: one more question in jobs where an upgrade is worth it.

## 2026-12-21 Smallest commits, one changelog commit per job

**Decision**: each commit is the smallest change that stands on its own (builds, passes the
quick gate, carries its tests and the docs it makes true); CHANGELOG lines are written
together in one `docs: update changelog` commit before a push (AGENTS.md rule 2,
WORKFLOW.md § Commits). **Why**: small commits can be cherry-picked onto other branches and
reverted alone; a CHANGELOG line in each commit makes nearly every cherry-pick conflict on
`CHANGELOG.md`. **Alternatives**: the changelog line in each commit (complete commits, but
conflicting cherry-picks); tests, code and docs in separate commits (a fix could be picked
without its regression test, and a test-only commit fails on its own). **Cost**: a
cherry-picked change needs its changelog line picked or written by hand.

## 2026-12-21 The user picks the branch

**Decision**: agents always ask, in the QA selector, which branch a change goes into (a new
branch, the current one, or another), even when nothing else is open (AGENTS.md rule 9).
**Why**: where a change lands (a pull request, a release branch, straight onto the default
branch) is the user's decision, and a wrong guess means moving commits around.
**Alternatives**: always a new `feat/`/`fix/` branch (wrong when the user works on one
branch, or wants the change on an existing one). **Cost**: one question in every job.

## 2026-12-21 Skills in `.agents/skills`, linked for Claude Code

**Decision**: the skills live in `.agents/skills/`, which Codex and Antigravity read; the
symbolic link `.claude/skills` points there for Claude Code, which reads only
`.claude/skills/`. **Why**: one copy of each skill for every agent; the vendor-neutral path
is read by two of the three without help. **Alternatives**: a copy per agent (they drift
apart); `.claude/skills` as the real directory and `.agents/skills` as the link (the same,
with the link on the side of the agents that read the shared path). **Cost**: a Windows
clone without symbolic links enabled (`core.symlinks`) gets a text file instead of the
link, and Claude Code finds no skills there.

## 2026-12-21 One `AGENTS.md` for every coding agent

**Decision**: `AGENTS.md` holds the instructions for every agent, with a table of what
each one reads, where its skills are and which tool is its QA selector (Claude Code
`AskUserQuestion`, Codex `request_user_input`, Antigravity `ask_question`), and how to
ask without one. `CLAUDE.md` only imports it (`@AGENTS.md`), because Claude Code reads
`AGENTS.md` itself only when there is no `CLAUDE.md`. **Why**: Codex, Antigravity and most
other agents read `AGENTS.md`; one file means no two agents follow different rules
(AGENTS.md rule 12). Procedures stay in `docs/agents/` and the skills, so `AGENTS.md`
stays short, well under Codex's 32 KiB and Antigravity's 24 KB per-file limits.
**Alternatives**: a file per agent (`CLAUDE.md`, `GEMINI.md`, ...) with copied rules
(they drift apart); a symbolic link `CLAUDE.md` → `AGENTS.md` (no place for lines only
Claude Code needs, and Claude Code's editing tools refuse to write through it).

## 2026-12-21 crates.io publishing off for now

**Decision**: the crates.io job of the deploy workflow is commented out; a tag makes the
GitHub release only. **Why**: the user stopped crates.io publishing in every project for
now, until they decide how it goes on. **Alternatives**: keep publishing here.

## 2026-12-22 Requirements name the major only

**Decision** (the user): dependency requirements in the `Cargo.toml` files name the major
only: `"1.2.3"` and `"1.2"` become `"1"`; before 1.0 the minor (`"0.32"`); `0.0.z`
requirements and those with an operator (`=`, `~`, ranges) are unchanged. **Why**: the
user's choice: an update within a major changes only `Cargo.lock`, which keeps the exact
versions; the manifests change for a new major. **Alternatives**: full `x.y.z`
requirements (every update edits the manifests). **Cost**: the manifests no longer state
the lowest version the code works with; a minimal-versions resolution could pick a release
without an API the code uses.

## 2026-12-22 One shared session state machine for every frontend

**Decision** (the user, QA selector: "shared view-models"): what a frontend shows and
does lives once, in `tgrs-app::session`: `Session` (sign-in, chat list, timeline,
composer, overlays, the menu, media, status), an `Action` enum (user input and the
backend's `BackendEvent`s), and `Session::update(action) -> Effects`. `Effects` carries the
backend commands to send and what the view must do to its retained widgets: scroll the
timeline, how its rows changed (GPUI's `ListState`), new text for an input box, focus.
Text boxes' text lives in the session; a toolkit with retained inputs (GPUI) reports
changes as actions and applies `Effects::inputs`. Toolkit things stay in the frontends:
focus handles, scroll handles, decoded images, the cursor position of a menu, mouse text
selection. The time comes from an injected `Clock`. **Why**: the GPUI and Xilem frontends
had copies of the same state and logic (sidebar filtering, timeline rows, jumps, the
selection, inline bots, overlays), and the TUI a third; egui and Rune would add two more.
One state machine makes every frontend behave the same, and it is tested without a
toolkit. **Alternatives**: shared helpers only (state still copied per frontend); one
view model per screen (more types, the same coupling through the store).

## 2026-12-22 One shared backend, driven over channels

**Decision**: `tgrs_app::bridge` owns the connection to Telegram for every frontend.
`Connection` signs in and holds the database key; `serve` runs the commands it receives
and sends events back, the same loop for the GUIs, the TUI and (with its own handler) the
demo. Requests run off the loop in queues (`bridge::backend::Queue`), one after another
within a queue, so that messages arrive in the order they were sent; a queued job is a
`futures` `BoxFuture`, which is why `tgrs-app` depends on `futures`. **Why**: the TUI and
the GUIs had two copies of every request, with different bugs. **Alternatives**: a
`tokio::spawn` per command (two messages sent quickly could arrive the wrong way round).

## 2026-12-23 Shared assets in `assets/`, embedded by `tgrs-app`

**Partly superseded** by "`tgrs-i18n` and `tgrs-assets`" (2026-12-23): `tgrs-assets` embeds them.

**Decision** (the user, QA selector: "`assets/` embedded"; "shared tokens for GUIs only"):
icons and design tokens live in `assets/` at the repository root. `tgrs_app::assets` embeds
them with `include_str!` and gives them out as `Icon` (an enum made from the file names,
so a missing file doesn't compile) and `Tokens` (W3C design tokens, parsed once, with the
user's `gui` settings applied). A design system never depends on a workspace crate, so the
frontends pass it a lookup function or the values. The TUI keeps `theme.toml` for its
colours and takes a glyph per icon from `icons/glyphs.json`. `crates/tgrs-app/assets` is a
symbolic link, so that a packaged crate has the files. `serde_json` reads the token file.
**Why**: each GUI had its own copies of the SVGs and the palette, and they had drifted
apart. **Alternatives**: files read at run time (the packages would have to install them,
and a missing one is found only when used); code generated from the tokens by a build
script (one more build step, for values read a few times at start).

## 2026-12-23 The TUI draws every session popup with one component

**Decision** (supersedes "A list popup's view model is the popup list's props" for these
popups): `screens/popup` draws whatever overlay or menu the shared session has open, from
the session's `DrawerVm` and `MenuVm`, as text, a text box, tabs and one list. The
seventeen popup screens it replaces are gone. The keymap keeps a section per popup with
its old command names, which are now aliases of one small set of popup commands
(`popup_next`, `popup_confirm`, `popup_bulk`...), so users' key files still work.
`nucleo-matcher` moved to `tgrs-app` with the chat search. **Why**: the popups' state and
rules live in the session (see "One shared session state machine"), and what was left of
each was the same list. **Alternatives**: a thin screen per popup (seventeen copies of the
same drawing, focus and mouse code). **Cost**: a popup looks as its shared view model
says; only a new kind of row can make one look different. The options that don't apply
are left out, as in the GUIs, no longer shown dimmed.

## 2026-12-23 TUI tests run the app over the demo backend

**Decision**: `app::test_support::DemoApp` runs the run loop's own functions on key and
mouse events against the offline demo backend, polled by hand, and reads the screen back
as text. **Why**: with the state in the session, what the TUI adds is the way from a key
to the session and back to the screen, which a test of one component misses. Nothing
waits or sleeps, so a run always gives the same result. **Alternatives**: hand-made
stores and component calls per test (kept where only drawing is tested); a real terminal
in a test (slow, and it needs one).

## 2026-12-23 Fluent texts in `assets/locales`, read by `tgrs_core::i18n`

**Partly superseded** by "`tgrs-i18n` and `tgrs-assets`" (2026-12-23): the loader is a crate of its own.

**Decision** (the user, QA selector: Fluent, "en only, all frontends"; the place is ours):
every text a user reads in a UI is a message in `assets/locales/en/*.ftl`, built in, and
code asks for it with `t!("key", name = value)`. The loader is in `tgrs-core` on
`fluent-bundle` (last released in May 2025, over a year ago, but Project Fluent's own
implementation, worked on this autumn, and what every other Fluent crate builds on): the
model's labels and TDLib's conversions need texts too, and every
crate that has any depends on `tgrs-core`. The design systems still take plain strings.
Messages without arguments are written out once and given as `&'static str`, since views
ask for them on every frame. Tests read the workspace's sources and fail when a key is
missing or unused, or its arguments differ from the message's. Left in the code: log
lines, `--help`, the errors of the config files and other start-up failures, search terms
sent to `@gif`, and the keymap's descriptions, which are the user's own file.
`crates/tgrs-core/locales` is a symbolic link, so that a packaged crate has the files.
**Why**: the same text was written in several frontends, in slightly different words, and
nothing could be translated. **Alternatives**: the loader in `tgrs-app`, as planned first
(the labels of core and tdlib would have to move there, away from their types);
`fluent-templates` or `i18n-embed` (macros and file watching for one embedded language);
keys as generated Rust functions (a build step; the test finds the same mistakes).
**Cost**: some messages are still put together from two, e.g. "Can't { $label }", which a
language with cases may need to split.

## 2026-12-23 One table of keyboard shortcuts; Xilem's event loop is ours

**Decision**: the graphical frontends' shortcuts are a list in `session::shortcuts`: a chord
such as `ctrl-shift-up` and its `Action`. A frontend only writes its toolkit's key press as
a chord. `tgrs-xilem` runs Masonry's event loop itself (`run/`, on `masonry_winit` and
`imaging_vello`, the versions Xilem uses) and takes the shortcuts out before Masonry sees
them. The focus moves with two small widgets of `tgrs-xilem-ui` (`focus/`). **Why**: only
GPUI had shortcuts, in its own code, and they were dead until something was clicked; Xilem
has neither shortcuts nor a way to move the focus, and its text box writes the letter of
`Ctrl+F`. **Alternatives**: a widget around the window that listens for keys (Masonry sends
them to the focused widget first, and to none without a focus). **Cost**: two more direct
dependencies to raise together with `xilem`.

## 2026-12-23 gpui-component for the GPUI frontend's widgets

**Decision**: `tgrs-gpui` uses `gpui-component` 1.1 (Apache-2.0, released this week, the
widget library most GPUI apps use) for text boxes, buttons, the context menu, the picker's
popover and tabs, and scrollbars. `tgrs-gpui-ui` wraps them and fills in its theme from the
shared tokens. Without features: no syntax highlighting. `deny.toml` allows the licences of
three of its dependencies (0BSD, CC0-1.0: no conditions) for those crates only. **Why**: our
own text box was one line without undo or word movement, and menus had no keyboard. **Kept
of our own**: what has no counterpart that fits: message text with spoilers and links
(`SelectableText`), avatars (Telegram's colors and initials; theirs picks both itself),
counts and the chat rows. **Alternatives**: `gpui-base` alone, its unstyled layer (more code
here for the same look). **Cost**: about 60 more crates; its version is tied to `gpui`'s
(`=0.3.0`), so both are raised together.

## 2026-12-23 fontique for the system's fonts

**Decision**: `tgrs_app::fonts` (feature `fonts`, the GUIs only) asks `fontique` 0.12
(Linebender's, part of Parley, the version Xilem has) which family `sans-serif` or
`monospace` is on this system, and for egui which file it is in. **Why**: GPUI knows only family names: with the default
`sans-serif` it took any font, one without bold here; Parley takes all sans-serif fonts at
once, and with them emoji without color; egui takes files. It loads fontconfig when it
runs (`fontconfig-dlopen`), because eframe turns that on for its own `fontique`, and the two
share the binding to fontconfig. **Alternatives**: `fontdb`, also here already,
takes the first alias in fontconfig's files, installed or not; running `fc-match`.

## 2026-12-23 What Xilem can't do yet

**Decision**: some things differ in `tgrs-xilem` until its toolkit allows them. `Ctrl+B` and the
other formatting keys format the whole message, because Masonry's text box doesn't tell what
is selected; and the two-step password is shown while it is typed, because it can't hide its
text. Menus open in the side panel, not at the pointer, and files can be dropped on the
window only on X11 (winit). **Alternatives**: a text box of our own on `parley` (a second editor with input
methods, selection and accessibility to keep up with Masonry's).

## 2026-12-23 egui for a frontend, tested through its accessibility tree

**Decision** (the user asked for the frontend): `tgrs-egui` uses `eframe` 0.38 with its default
features but two: it draws with `wgpu`, which Xilem already brings, and has Wayland, X11 and a
clipboard. `default_fonts` is off because tgrs bundles no fonts; only the tests use egui's, to
look the same everywhere. `accesskit` is off because it can't be built here: egui takes
`accesskit_unix` on `async-io` and Xilem on `tokio`, Cargo turns both on in one workspace, and
the crate refuses that. So **screen readers can't read `tgrs-egui`** until one of them lets us
choose. `winit` is named only to have its own default features. `egui_extras` loads pictures, GIFs and SVGs. The session's shortcuts are
taken out of the raw input before egui sees it (`keys/`), so egui's own handling of `Ctrl+C`,
`Ctrl+X` and `Ctrl+V` is off. The timeline is a list of our own (`molecules/list`), because
egui's `ScrollArea` needs all heights up front and starts at the top. Its tests run the whole
app over the demo backend, polled by hand, and read the screen back from the tree made for
screen readers (`egui_kittest`, tests only). Files can be dropped on the window only on X11
(winit). **Alternatives**: a patched copy of `egui-winit`
(three thousand lines to keep up to date for one line of its manifest); `eframe` with `glow` (a
second graphics stack); comparing
screenshots, which change with every font and driver.

## 2026-12-23 An empty gpui_platform_web

**Decision**: `[patch.crates-io]` replaces GPUI's browser backend with an empty crate
(`patches/gpui_platform_web`). **Why**: it is never compiled for a desktop, but Cargo still
resolves it, and it wants exactly `unicode-properties` 0.1.3 while egui 0.38 needs 0.1.5, so
the two can't be in one workspace. Remove it once GPUI allows newer versions.
**Alternatives**: egui 0.36, two releases old; a workspace of its own for egui, outside the
gates and the shared lock file.

## 2026-12-23 Rune for a frontend, from git

**Decision** (the user asked for the frontend): `tgrs-rune` uses
[anomalyco/rune](https://github.com/anomalyco/rune) from git at a pinned revision. It has no
releases, and `rune` on crates.io is a scripting language. Its default features are off and the
ones for a desktop window, text, pictures and screen readers on; fonts are the system's, and only
the tests build Rune's own in (`embedded-fonts`), to look the same everywhere. Rune calls
`TelegramApp::poll` before each frame and after each handler, so handlers only dispatch the
session's actions and `poll` applies their effects (focus, scrolling, the window's title). What
changes while Rune lays the screen out, such as rows coming into view, is dispatched after the
frame (`dispatch_later`). The session's shortcuts are taken before Rune's (`keys/`). Its tests
run the whole app without a window over the demo backend and read the elements back.
**Alternatives**: a fork or a vendored copy (ours to keep up to date). **Cost**: updating means
moving the revision by hand and reading what changed, since the API promises nothing yet; a
version of tgrs with this crate can't go to crates.io.

## 2026-12-23 No `unsafe` at all

**Decision** (the user): TDLib's synchronous call (`td_execute`) is bound in our fork of
tdlib-rs, as `tdlib_rs::execute`, next to its other C calls. tgrs calls no C itself any more, so
the workspace sets `unsafe_code = "forbid"`, which no module can allow. **Why**: one place holds
the C API and its safety rules. **Alternatives**: keeping the binding in `tgrs-tdlib` (the entry
of 2026-12-06). **Cost**: a difference more between the fork and upstream.

## 2026-12-23 `tgrs-i18n` and `tgrs-assets`

**Decision** (the user, QA selector: "Workspace, embedded"): the texts and their loader are a
crate of their own, `tgrs-i18n`, below `tgrs-core`, because the model's labels need texts; the
icons, the design tokens and finding the system's fonts are `tgrs-assets`. Neither depends on
a workspace crate, so `Tokens` takes the font size and density, not the settings.
Everything stays built into the binaries. **Why**: the domain crate no longer depends on
Fluent, nor the application's services on what only the frontends draw with. **Alternatives**: files in
`~/.config/tgrs/` that replace the built-in ones; generic libraries in repositories of their
own.

## 2026-12-23 `gui.fonts_fallback`: only the fonts the settings name

**Partly superseded** by "No bundled `signs.ttf`: SVG icons for read receipts and custom reactions"
(2026-12-28): `assets/fonts/signs.ttf` is removed.
**Partly superseded** by "`"system"` in `[fonts] fallback`" (2026-12-31): by default no box is empty
any more.

**Decision** (the user, QA selector: "Empty box"): the GUIs draw text with `gui.font_family`
and the families of `gui.fonts_fallback`, by default the system's `sans-serif`, `monospace`
and `emoji`; a character none of them has is an empty box. `tgrs_assets::fonts` finds their
files, and each toolkit is told to look for no others: egui without its `system_fonts`,
Rune with `set_system_fonts(false)`, Xilem by giving Masonry another `FontContext` once its
window exists (it has no option for it). The signs tgrs writes itself, such as the ticks of a
read message, are in a font of 700 bytes, `assets/fonts/signs.ttf`, which comes after all
others: Noto Sans has none. **Why**: looking through every font of the system
costs time and memory at start, and picked fonts nobody chose. **Alternatives**: the list
first and then the whole system (nothing missing, nothing saved). **Cost**: someone who reads
a script that their `sans-serif` lacks has to name a font for it. GPUI's Linux platform always
lists the system's fonts and takes what the list lacks from them; that can't be turned off
from outside.

## 2026-12-23 Wayland only

**Decision** (the user's): tgrs is for Linux on Wayland, on modern compositors: Hyprland, niri
and KWin have to work, sway and COSMIC may lack something, GNOME and X11 aren't supported.
Without X11 in egui, Rune, GPUI and the terminal client. The clipboard is one module,
`tgrs_app::clipboard`, on `wl-clipboard-rs` and the data-control protocol, instead of `arboard`,
which wraps the same crate and brings X11; egui's text boxes use it too, for egui's own
`clipboard` feature has both. No client draws its own title bar (egui's came with winit's
defaults). Rune is without `accessibility` (the user's choice), `dbus` and `desktop-shell`:
no tray, menus or portals of its own are used. **Why**: code that never runs here still has to
be compiled, audited and loaded. **Cost**: no screen readers in tgrs-rune, no pasting with the
middle button in tgrs-egui, no clipboard under GNOME. Xilem still compiles X11 in: Masonry's
winit asks for it, and only a fork could take it out.

## 2026-12-23 tgrs-xilem draws with `imaging_vello_gpu`, on Xilem's main branch

**Decision** (the user, QA selector: "Pin Xilem's git main"): the GPU renderer of Vello
(`vello_gpu`: strips worked out on the CPU, drawn with ordinary shaders) instead of classic Vello
with its compute shaders. `imaging_vello_gpu` 0.0.4 needs an `imaging` that Xilem 0.5 doesn't
have, so `xilem` and `masonry_winit` come from its repository, pinned to a commit. **Why**: scrolling
the demo's chat takes the GPU 0.92 ms a frame instead of 1.45, and the CPU 2.00 ms instead of
2.25, with the same memory (237 MB) and start (medians of 3, Radeon Vega, 1100x850).
**Alternatives**: waiting for Xilem 0.6; patching 0.5 (a fork to keep). **Cost**: a git
dependency until 0.6, and Vello's old renderer is still compiled in, for `xilem` itself names it.

## 2026-12-25 Telegram API compliance, `tgrs-client` facade, and own `grammers` fork

**Partly superseded** by "`grammers` is the default backend" (2026-12-27): `tdlib` is off by default.

**Decision** (the user, `GRAMMERS_PLAN.md` + QA selector):
- Remove `[privacy] appear_online` and `send_typing` to comply with Telegram API terms §1.4
  (server-side Telegram privacy settings stay; legacy config keys are ignored).
- Show official Telegram sponsored messages in public channels as a distinct card at the bottom
  of the channel timeline across all five frontends, gated behind a default-on Cargo feature
  `sponsored-messages` (disabling it does not comply with terms §3.3).
- Keep `tgrs-tdlib` and the future `tgrs-engine` both as optional Cargo features (`tdlib` on by
  default; `--no-default-features` compiles demo/tests only, returning a clear error if launched
  live without a backend) behind a new backend-agnostic `tgrs-client` facade crate, selectable
  at runtime via `[telegram] backend`.
- Maintain an independent `grammers` repository at `../grammers` (wired via local `path`
  dependencies until pushed to `https://github.com/Gigas002/grammers`), linking system
  `libsqlite3` (no `rusqlite` `bundled` feature) to match `tgrs`'s system-libraries policy, with
  `turso` as an optional alternative storage feature.

**Why**: complies with Telegram's API terms for both backends, removes `tdlib-rs` leakage
outside `tgrs-tdlib`, allows building TDLib-free binaries immediately once `tgrs-engine` lands,
and avoids bundling native C libraries.
**Alternatives**: keeping `tdlib` non-optional until the final switch; bundling SQLite in
`rusqlite`; pinning sponsored messages as a sticky bar above the composer.
**Cost**: extra feature-gate matrix coverage (`minimal` has no live backend) and requiring
system `libsqlite3` when building `grammers` / `tgrs-engine`.

## 2026-12-27 `tgrs-rune` on Windows

**Partly superseded** by "TDLib is the default backend on Windows too" (2026-12-27),
"`keyring` for the system keychain" (2026-12-27), "Symbolic links in a Windows clone"
(2026-12-27), "Every GUI on Windows" (2026-12-27) and "The TUI on Windows" (2026-12-27).

**Decision** (the user asked for the Rune frontend to build on Windows): `tgrs-rune` and the
crates below it build for `x86_64-pc-windows-msvc`; this narrows "Wayland only" (2026-12-23),
which holds for every other frontend. Rune draws and opens windows there by itself. The backend
is `grammers`, also by default, because our tdlib-rs refuses any system but Linux. What the
desktop does for tgrs has a Windows side in the same modules of `tgrs-app`: `clipboard-win`
(clipboard), `rfd` (file dialog), `open` (links and files), `windows-native-keyring-store`
(Credential Manager, the sibling of the store used on Linux). They are dependencies for Windows only, and
the Linux ones for the rest. All four are safe to call, for the workspace forbids `unsafe`.
SQLite is built in (`rusqlite`'s `bundled`): Windows has no system `libsqlite3`. More file types
are refused as programs, and names Windows reads as devices or paths are changed on saving. An image copied only as a bitmap, as PrintScreen does, is pasted as a PNG.
`crates/tgrs-assets/assets` and `crates/tgrs-i18n/locales` stay symbolic links, and a build
script in each follows them, because Git for Windows checks a link out as a text file.
**Alternatives**: TDLib on Windows (a change to the fork, and a TDLib build to install);
`turso` for storage (experimental); `core.symlinks` in every clone (a setting to know about);
`arboard` for the clipboard (it gives images only decoded, not the files they were).
**Cost**: `cargo build` with the default features fails on Windows, as `tdlib` is one of them;
CI doesn't build for Windows, so a change can break it unseen. A click on a notification
doesn't open its chat there.

## 2026-12-27 `tgrs-windows`: Windows' side in a crate of its own

**Partly supersedes** "`tgrs-rune` on Windows" (2026-12-27): where the code is, not what it does.
**Partly superseded** by "Windows' library versions in the workspace's manifest" (2026-12-27),
"Built-in SQLite is asked for in `tgrs-windows`" (2026-12-27), "`keyring` for the system
keychain" (2026-12-27) and "Symbolic links in a Windows clone" (2026-12-27).

**Decision** (the user): the clipboard, file dialog, opening of files, Credential Manager,
directories and file name rules of Windows are the crate `tgrs-windows`, which only `tgrs-app`
depends on, and only on Windows. The versions of its libraries are in its manifest, an
exception to keeping them in the workspace's. **Why**: the code for Linux stays as it was, but
for a few `cfg`s that call the crate. What can't move stays: the build scripts that find the
linked assets, SQLite's `bundled` in `tgrs-engine`, and the default backend in the
configuration. **Alternatives**: modules inside `tgrs-app` (as it was at first: a Windows side
next to each Linux one). **Cost**: one crate more, and versions in two places.

## 2026-12-27 Windows' library versions in the workspace's manifest

**Partly supersedes** "`tgrs-windows`: Windows' side in a crate of its own" (2026-12-27): where
the versions are.

**Decision** (the user): the versions of `clipboard-win`, `open`, `rfd` and
`windows-native-keyring-store` are in `[workspace.dependencies]` like all others, as a group of
their own with a comment that they are only for Windows. **Why**: every version is in one place,
without an exception to remember. **Alternatives**: the `cfg(windows)` check in the workspace's
manifest too (Cargo takes no `target` section in a manifest without a package, so it stays in
`tgrs-windows`); the versions in that crate, as they were.

## 2026-12-27 TDLib is the default backend on Windows too

**Superseded** by "`grammers` is the default backend" (2026-12-27).

**Partly supersedes** "`tgrs-rune` on Windows" (2026-12-27): `grammers` is the only backend
there, but not the default one.

**Decision** (the user): `[telegram] backend` is `tdlib` by default on every system, and on
Windows the configuration has to say `grammers`. **Why**: the shared configuration has no case
for Windows. **Alternatives**: `grammers` by default there, as it was at first. **Cost**:
without that line, tgrs can't connect on Windows; it says that `tdlib` isn't in the build.

## 2026-12-27 Built-in SQLite is asked for in `tgrs-windows`

**Partly supersedes** "`tgrs-windows`: Windows' side in a crate of its own" (2026-12-27): what
can't move there.

**Decision** (the user): `rusqlite`'s `bundled` is a feature `sqlite` of `tgrs-windows`, which
`tgrs-app`'s `sqlite` turns on, and `tgrs-engine` says nothing of Windows. `tgrs-windows` doesn't
use `rusqlite` itself: Cargo builds one `rusqlite` with the features all crates ask for.
**Why**: `tgrs-engine` stays as it was before the port. **Alternatives**: `bundled` for Windows in
`tgrs-engine`, as it was at first. **Cost**: `tgrs-engine` built or tested on Windows without
`tgrs-app` doesn't link, unless the system has a `sqlite3.lib`.

## 2026-12-27 `keyring` for the system keychain

**Partly supersedes** "`tgrs-rune` on Windows" and "`tgrs-windows`: Windows' side in a crate of
its own" (both 2026-12-27): Credential Manager is no longer in `tgrs-windows`.

**Decision** (the user): `keyring`, at the revision of 5.0.0-alpha.2, replaces `keyring-core`,
`zbus-secret-service-keyring-store` and `windows-native-keyring-store`. It re-exports the first
and opens the other two, in the same versions and with the same settings, so saved keys are
found. Only its features `zsecret` and `windows` are on: each system has one store to prefer.
**Why**: one dependency, and no `cfg` of ours for the keychain. **Alternatives**: `keyring` 4 (an
older store for Linux); waiting for the release of 5.0. **Cost**: an alpha from git until then;
on Windows also `regex`, for a search we don't use.

## 2026-12-27 Symbolic links in a Windows clone

**Partly supersedes** "`tgrs-rune` on Windows" and "`tgrs-windows`: Windows' side in a crate of
its own" (both 2026-12-27): no build script finds the linked assets.

**Decision** (the user, as the review of the port asked): `tgrs-assets` and `tgrs-i18n` read
their files through the links `assets` and `locales` by a plain path on every system, without
build scripts or variables set by them. A clone on Windows needs `core.symlinks=true` and
Developer Mode, as the README says. **Why**: the code has no case for Windows.
**Alternatives**: a build script in each crate that follows a link checked out as a text file, as
it was at first; paths out of the crate (a packaged crate wouldn't have the files). **Cost**: a
Windows clone without the setting doesn't build.

## 2026-12-27 Every GUI on Windows

**Partly superseded** by "The TUI on Windows" (2026-12-27): the TUI builds there too.

**Partly supersedes** "`tgrs-rune` on Windows" (2026-12-27): "Wayland only" (2026-12-23) no longer
holds for the other GUIs there.

**Decision** (the user): `tgrs-egui`, `tgrs-gpui` and `tgrs-xilem` are documented as building on
Windows, like `tgrs-rune` and with the same features. The TUI is left out. **Why**: they build
and start there with no change to their code, for what they need of Windows is in `tgrs-app` and
their toolkits. **Alternatives**: the TUI too (its external editor and its suspending use Unix
calls). **Cost**: three more programs that CI doesn't build for Windows; only their demos were
tried there.

## 2026-12-27 The TUI on Windows

**Partly supersedes** "`tgrs-rune` on Windows" and "Every GUI on Windows" (both 2026-12-27):
"Wayland only" (2026-12-23) no longer holds for the TUI there, and it is no longer left out.

**Decision** (the user): `tgrs-ratatui` builds on Windows too. Suspending it, and the permissions of
the editor's temporary file, are for Unix only. Windows reports the terminal's focus unasked, so
the focus does nothing there. **Why**: these three places were all that kept it from building and
working. **Alternatives**: calls of `tgrs-windows` for them (there is nothing to put in their
place). **Cost**: crossterm gives no pastes on Windows, so a pasted text comes as keys, and dropped
files as typed paths; the default editor stays `vi`, which is seldom there.

## 2026-12-27 `tgrs-linux`: Linux' side in a crate of its own

**Decision** (the user): what only Linux has moves from `tgrs-app` to the crate `tgrs-linux`,
next to `tgrs-windows`, and `tgrs-app` is a layer above both. The two offer the same functions,
and `tgrs-app` picks one of them in `lib.rs`. They have no common trait, for only one of them is
ever in a build, and the compiler finds a function that is missing. What tgrs decides stays in
`tgrs-app`: which links are opened, how files are named, when a notification is shown; so does
the keychain, as `keyring` covers both systems. Types shared by the two are the standard
library's, such as `io::Error`. `tgrs-linux` depends on `tgrs-i18n`, for the errors that name
a portal. **Why**: one `cfg` in place of one in every function, and a
third system is one more crate. **Alternatives**: the name `tgrs-wayland` (only the clipboard is
Wayland's, and ARCHITECTURE.md §4.1 has the name for a crate that owns windows); moving only
what uses `ashpd` and `wl-clipboard-rs`. **Cost**: one crate more, and a function for one system
needs its counterpart for the other.

## 2026-12-27 A patched zbus 5

**Decision** (the user asked for a local patch): `[patch.crates-io]` replaces zbus 5.19.0 with a
copy (`patches/zbus`) that ignores header fields and flags it doesn't know, as the D-Bus
specification asks. **Why**: with either, zbus stopped reading its connection
(RUSTSEC-2026-0724), which fails the `deny` gate. Only zbus 6.9 has the fix, and GPUI and Xilem
want zbus 5 (`accesskit_unix`, `ashpd` 0.13, `atspi`). The fix for the fields follows zbus' own
(z-galaxy/zbus#2251), written for the parser of 5; unknown flags are dropped. A test in
`tgrs-linux` sends such messages to a zbus 5 connection. The version stays 5.19.0: `cargo-deny`
matches advisories only against crates from a registry. Remove the copy once GPUI and Xilem are
on zbus 6, or a zbus 5 has the fix. **Alternatives**: an `ignore` in `deny.toml`, which leaves the
bug; a fork in git, one more repository to keep. **Cost**: 18,500 lines in the repository, and
neither `cargo update` nor `cargo-deny` tells of later zbus 5 releases and advisories: they have
to be looked up by hand.

## 2026-12-27 `grammers` is the default backend

**Supersedes** "TDLib is the default backend on Windows too" (2026-12-27), and the default in
"Telegram API compliance, `tgrs-client` facade, and own `grammers` fork" (2026-12-25).

**Decision** (the user): `[telegram] backend` is `grammers` by default, and so are the Cargo
features; TDLib is the backup, in builds with `--features tdlib`. Whoever signed in through TDLib
signs in again, or asks for `tdlib`: the default doesn't depend on which database is found. The
published programs have no TDLib. `tgrs-tdlib` isn't in the workspace's `default-members`, so a
plain `cargo build` needs no TDLib; the gates still cover it. **Why**: one default for every
system, and building and publishing without TDLib. **Alternatives**: keeping TDLib where its
database exists; publishing Linux programs with both, which don't start without the exact TDLib
installed. **Cost**: a new sign-in; no secret chats; tgrs doesn't start without a connection, as
the engine asks Telegram before it shows anything; and the switch comes before the live checks of
[COMPLIANCE.md](COMPLIANCE.md) §3.

## 2026-12-27 Windows in CI and in releases

**Decision** (the user): every push builds the workspace in release mode on Windows, and runs
clippy and the tests there, all with the default features and without `tgrs-tdlib`. A release has
a `.zip` with each frontend for Windows next to the Linux archives. The programs link the C
runtime statically (`.cargo/config.toml`). **Why**: the port was only ever checked by hand; and a
program from a release has to start on a Windows without the Visual C++ redistributable.
**Alternatives**: all three feature levels (three times the jobs for little code that depends on
them); no programs until they are tried more. **Cost**: slower runs and more cache; the programs
aren't signed, so Windows warns about them.

## 2026-12-28 Self-destructing media isn't shown with `grammers`

**Decision** (the user): a photo, video, voice message or file with a self-destruct timer is a
text, "open it in Telegram on your phone"; `tgrs-engine` never learns of its file, so nothing can
download, show or keep it. What versions up to 0.4.0 stored is deleted once, at the first start:
it doesn't say which of it had a timer. **Why**: Telegram's API terms (§1.4) forbid keeping such
content from disappearing, and Telegram Desktop treats media to view once the same way.
**Alternatives**: showing it, starting its timer and deleting it afterwards: every copy in five
frontends (cache, preview, external viewer) would have to go too. **Cost**: such media can't be
seen in tgrs; messages and files are downloaded again after the update.

## 2026-12-28 Telegram's updates in `tgrs-engine`

**Decision** (the user, on receiving them; the rest follows from it): from the sign-in on, a task
of the client asks its transport for updates and gives them to `UpdateApplier`. Order, gaps and
lost connections are left to `grammers`' `UpdatesReceiver`; where it stopped is saved in
`engine.db` after a batch is applied, so a crash repeats a batch and never loses one. The
`access_hash` of channels is saved with it: without it, what was missed in a channel can't be
asked for. Deleted messages go with their photos and files, but not stickers and GIFs, which other
messages share. A page of history also removes the stored messages it no longer has, for Telegram
doesn't list every deletion after a long absence. Notifications are only shown for messages of the
last five minutes: what was missed counts as unread. **Why**: without updates, messages that were
deleted or expired stayed, and new ones showed only after opening a chat again.
**Alternatives**: asking `updates.getDifference` now and then, which is late, and needs the
rules for gaps written once more. **Cost**: at a start, one request for each channel known.

## 2026-12-28 One `theme.toml` for every frontend

**Decision** (the user, QA selector): the look and the layout of all five frontends are in one
`theme.toml`, read by `tgrs_app::theme` and applied when it is saved. Panels have a side, a size,
an order and a visibility, and ordered lists of buttons; the user's own buttons run actions of
tgrs. The look's keys of `[gui]` and `[tui]` move there without a fallback (breaking). The only
built-in theme is Night. **Why**: the GUIs couldn't be themed at all, and a theme that is one file
can be shared. **Alternatives**: a second file for the layout, which keeps it when the theme
changes; a tree of nested panels, which is hard to write and to build in five toolkits; buttons
that run programs, which would let a downloaded theme do so.

The file's changes are found by looking at it once a second, not with a file watching library.
**Why**: it also works for a file that appears later, that an editor replaces, or that is a link
into another directory (dotfile managers), each of which needs care with `inotify`, and it adds no
dependency. **Cost**: up to a second until a change shows, and one `stat` a second.

## 2026-12-28 The terminal's layout is `[panels]` and `[ui]`

**Decision**: `tgrs-ratatui` takes from `[panels]` whether the chat list, the composer and the
status bar are shown and at which side; the other panels it has not, or shows as popups. Sizes are
in `[ui.panes]`, the title bar, which no other frontend has, in `[ui.title_bar]`. **Why**: a theme
that moves the chat list to the right does so everywhere, but a size in logical pixels says
nothing in cells. A hidden pane is shown while it has the focus, for a key that goes to it would
seem broken otherwise. **Alternatives**: dividing the pixels by a cell's assumed size, which gives
odd widths; a layout of the terminal's own, which says the same thing twice.

The buttons of `[buttons]` go on the title bar and the status bar, beside items such as the open
chat or the number of unread messages, and only with a text. **Why**: those are the terminal's
bars; the lists of `[panels.header]` and `[panels.composer]` are made of icons, for which a
terminal has no room, and hold what the keys do there.

## 2026-12-28 tgrs-xilem leaves out fonts made of pictures

**Decision**: fonts whose glyphs are pictures (`CBDT` or `sbix` tables and no `COLR`), such as Noto
Color Emoji, are not given to Masonry; an emoji only they have is an empty box. **Why**:
`vello_gpu` 0.5 draws such glyphs only from its glyph atlas, which `imaging_vello_gpu` 0.0.4 never
turns on, and panics otherwise: one emoji on the screen closed the app. **Alternatives**: classic
Vello, which draws them (it is slower: see "`tgrs-xilem` draws with `imaging_vello_gpu`"); a fork
of `imaging_vello_gpu`. **To go** when a version of it turns the atlas on.

## 2026-12-28 License switched to `AGPL-3.0-or-later`

**Decision** (the user, QA selector): `tgrs` (the workspace manifest and `patches/gpui_platform_web`)
is licensed under the GNU Affero General Public License v3.0 or later (`AGPL-3.0-or-later`),
replacing the previous `MIT OR Apache-2.0` dual license. `LICENSE-MIT` and `LICENSE-APACHE` are
replaced by `LICENSE` (the verbatim GNU AGPL v3 text), and upstream `tgt`'s copyright and MIT
permission notice are preserved in `NOTICE`; `patches/zbus` keeps its upstream MIT license.
`deny.toml` allows `AGPL-3.0-or-later`. **Why**: strong network copyleft for the project as a
whole while retaining forward compatibility with later AGPL versions and honoring MIT's
notice-retention clause for remaining upstream `tgt` code. **Alternatives**: `AGPL-3.0-only`
(pins strictly to v3 without future FSF revisions); removing upstream notices altogether (risks
dropping required MIT attribution for remaining forked code); adding per-file SPDX headers to
every `.rs` file (churn across the whole codebase without matching Rust conventions).

## 2026-12-28 The time zones are built in on Windows

**Decision**: `jiff` enables the feature `tzdb-bundle-platform`. **Why**: Windows keeps no zone
database that `jiff` can read, so every timestamp was shown in UTC. **Alternatives**:
`tzdb-bundle-always` (Linux has its own system zones kept up to date by the OS). **Cost**: bundles
`jiff-tzdb` in Windows builds, so new zone rules arrive with updates.

## 2026-12-28 No bundled `signs.ttf`: SVG icons for read receipts and custom reactions

**Partly supersedes** "`gui.fonts_fallback`: only the fonts the settings name" (2026-12-23).

**Decision** (the user, QA selector): `assets/fonts/signs.ttf`, `assets/fonts/signs.py`, and
`tgrs_assets::fonts::SIGNS` are removed. The two signs that font existed for (`✓`/`✓✓` read
receipts and `✦` custom-emoji reaction badges) are now plain-text SVG icons
(`assets/icons/check.svg`, `check_double.svg`, `star.svg`) rendered through the existing icon
pipeline across all four GUI frontends (`tgrs-egui`, `tgrs-gpui`, `tgrs-rune`, `tgrs-xilem`).
`tgrs-ratatui` continues to draw terminal characters from `glyphs.json` and `ReadMark`. **Why**:
eliminates the last binary font asset from `assets/`, renders crisply at any DPI, and removes
custom font registration code. **Alternatives**: relying on system fallback fonts (shows empty
boxes on Noto Sans).

## 2026-12-28 Reworked GUI UX defaults and reversible `theme.toml` knobs

**Decision** (the user, QA selector): the reworked Telegram Desktop-style UX backported from
`selpats/tgrs` is enabled by default across all four GUI frontends (`tgrs-egui`, `tgrs-gpui`,
`tgrs-rune`, `tgrs-xilem`), with every behavior reversible through `theme.toml` and without
introducing any new theme/wallpaper file formats (no `.tdesktop-theme`, `.style`, or `.tgv`):

- `[chat]`: `bubble_tails = true` (directional corners on grouped and last-in-group bubbles) and
  `group_window_secs = 600` (10-minute message grouping window).
- `[panels.status]`: `style = "toast"` (floating transient status notices; `"bar"` restores the
  classic full-width bar).
- `[panels.info]`: `mode = "modal"` (profiles stay in the 3rd column while Settings, Menus, Search,
  and pickers open in a centered dimmed modal; `"panel"` restores all overlays in the side column).
- `[panels.chats]`: `topics_avatar_strip = true` (keeps a compact avatar-only chat strip beside
  forum topics; `false` restores full-width topics).
- Shared multi-step sign-in (Welcome, QR code, phone entry with searchable country picker backed
  by `tgrs-core::countries`, login code with SMS resend, 2FA password keeping the show-password
  toggle, registration, and back navigation) lives in `tgrs-app::session::auth`.
- Categorized Settings (`Privacy & security`, `Advanced`, plus quick links to profile,
  notifications, and shortcuts) with back navigation, icons in pointer menus, and right-clicking
  the Send button for "Send without sound" live in `tgrs-app::session`.

**Why**: keeps one source of truth for state, view models, and theming across all four GUIs while
giving users the updated layout out of the box and full opt-out via `theme.toml`. **Alternatives**:
hard-coding the new layout in one frontend or adding external `.tdesktop-theme`/`.style` parsers
(diverges frontends and adds format maintenance).

## 2026-12-29 Purge `tgrs-egui` and `tgrs-egui-ui` from the workspace

**Supersedes** "egui for a frontend, tested through its accessibility tree" (2026-12-23).

**Decision** (the user, QA selector, `#33`): remove `crates/tgrs-egui`, `crates/tgrs-egui-ui`,
and workspace dependencies `eframe`, `egui`, `egui_extras`, `egui_kittest`, and direct `winit`.
**Why**: `tgrs-rune` is the 1st-class GUI, `tgrs-gpui` and `tgrs-ratatui` are 2nd-class, and
`tgrs-xilem` is 3rd-class; maintaining a fourth GUI (`tgrs-egui`) duplicated every UI change,
lengthened CI builds, and carried `accesskit`/`winit`/`unicode-properties` friction.
**Alternatives**: keeping `tgrs-egui` as a reference frontend (too costly across M2–M8).

## 2026-12-29 `tgrs-engine` M3 parity and opt-in `cdn` feature gate

**Decision** (the user, QA selector, `#36`–`#42`): `tgrs-engine` adopts `Gigas002/grammers` M2+M3
opt-in features (`scheduler`, `transfers`, `desktop-updates`, `entities`, `auth-extended`,
`reactions`, `stickers`, `inline-bots`, `account-settings`, `folders`, `topics`) under its default
`grammers` backend so every already-exposed `tgrs-app` workflow reaches 1:1 parity with `tgrs-tdlib`,
while SHA-256 verified CDN downloads (`grammers-client/cdn` + `grammers-crypto/cdn`) stay opt-in
behind an off-by-default `cdn` Cargo feature wired through `tgrs-engine` -> `tgrs-client` ->
`tgrs-app` -> all four frontends. **Why**: gives default builds full desktop-client parity (rich
entities/Markdown, albums/`silent`, >100 dialog pagination, forums, real stickers/reactions/inline
bots, notifications, and live updates) without bloating minimal `grammers` builds or enabling CDN
redirect code paths unless explicitly requested. **Alternatives**: enabling `cdn` by default or
gating core messaging parity features off by default (would leave `tgrs-app`'s existing UI stubs
broken in default builds).

## 2026-12-30 Pin `grammers v0.13.0` (`d5a6a30`) and adopt dedicated file connections & CDN RSA keys

**Decision** (the user, QA selector): pin all `grammers-*` workspace dependencies to
`Gigas002/grammers` `v0.13.0` (`d5a6a30`, incorporating PR #18 Layer 238 + M4 helpers, PR #19 audit
& transport/file/CDN/proxy overhaul, and PR #20 typed wrappers), route `tgrs-engine` file downloads
through `SenderPoolHandle::invoke_for_files` (`FileConnection::Download(0..2)`), and upgrade
`--features cdn` to load Telegram's CDN RSA PEM keys via `help.getCdnConfig` ->
`SenderPoolHandle::set_cdn_keys` -> `SenderPoolHandle::invoke_in_cdn` with automatic key reload,
expired-key retry, and main-DC fallback. Keep `tgrs-engine`'s `keyring_crypto` on `TGRS_ENGINE_V1`
(high-entropy 256-bit OS keychain secret, not a user passphrase) rather than Argon2id stretching so
existing encrypted `engine.db` files remain compatible with zero open latency regression. Defer
refactoring existing raw TL calls in `tgrs-engine` onto PR #20's new typed wrappers (`profile`,
`drafts`, `message-links`, `sponsored`, `file-cache`) to a dedicated cleanup pass. **Why**: captures
all PR #19/#20 reliability, performance, FakeTLS `ee` proxy, and Layer 238 fixes and makes
`--features cdn` authenticate against real Telegram CDN RSA keys without churning `transport/grammers.rs`
right before M4 UI work. **Alternatives**: pinning without updating `download_file_chunk`/`download_cdn_chunk`
(leaves `--features cdn` calling `invoke_in_dc` without CDN RSA keys and blocks interactive RPCs
during large downloads), or rewriting all raw TL calls in the same PR (large risk right before M4).

## 2026-12-30 Milestone 4 UI parity choices (`#43`–`#48`)

**Decision** (the user, QA selector):
- Syntax highlighting for fenced code blocks (`#44`) uses a lightweight, zero-dependency,
  `#![forbid(unsafe_code)]` lexical tokenizer in `tgrs-core::syntax` (~15 common languages) rather
  than pulling in `syntect` or `tree-sitter`.
- `Ctrl+K` (`#47`) is context-aware matching official Telegram Desktop: when the composer has focus
  and non-empty text or a selection, `Ctrl+K` inserts a Markdown link `[selected](https://)`;
  otherwise it focuses the sidebar chat search filter (`FocusChatFilter`).
- Penpot design-system MCP sync is deferred out of the overnight M4 implementation pass; visual
  geometry and component anatomy updates are recorded in `docs/TDESKTOP_UI_SPEC.md`.

**Why**: keeps binary size, compile time, and `cargo-deny` surface tiny while delivering crisp code
highlighting across `tgrs-rune`, `tgrs-gpui`, and `tgrs-ratatui`, and matches `tdesktop` muscle
memory for `Ctrl+K`. **Alternatives**: adding `syntect` (large binary/compile footprint and
Oniguruma/regex deps) or giving link-insert a non-standard chord.

## 2026-12-30 Milestone 5 opt-in features (`#49`–`#53`, `#75`) and `tgrs-tdesktop-theme` crate

**Decision** (the user, QA selector):
- Every Milestone 5 feature is **off by default** behind its own granular Cargo feature wired across
  `tgrs-engine`, `tgrs-tdlib`, `tgrs-client`, `tgrs-app`, and all four frontends: `timed-ttl` (`#49`),
  `contacts` (`#50`), `scheduled-messages` (`#51`), `bot-keyboards` (`#52`), `extended-profile`
  (`#53`), and `tdesktop-theme` (`#75`).
- **Supersedes the 2026-12-28 decision rejecting `.tdesktop-theme` / `.tdesktop-palette` support**:
  Telegram Desktop theme import/export and Cloud Themes (`account.getThemes`, `installTheme`,
  `createTheme`, `updateTheme`, `saveTheme`) now live in a dedicated `#![forbid(unsafe_code)]`
  workspace crate `crates/tgrs-tdesktop-theme` enabled only when `--features tdesktop-theme` is
  passed. It implements a zero-panic `.tdesktop-palette` parser/serializer (with alias-cycle
  detection) and a bounded Store/Deflate ZIP reader/writer on `flate2` (already in `Cargo.lock`,
  enforcing max 32 entries, max 16 MiB total uncompressed, max 1 MiB palette, path-traversal and
  CRC-32 checks against zip bombs), mapping bidirectionally onto `tgrs`'s `theme.toml`.

**Why**: preserves minimal default binary size and attack surface while allowing users who opt in to
share/edit official Telegram Desktop & Cloud themes and enable contacts, scheduling, bot keyboards,
TTL controls, and extended profile tools without pulling in the heavy `zip` crate family.
**Alternatives**: bundling `zip` crate (new transitive deps/advisories) or enabling M5 features by
default (contradicts the milestone's opt-in contract).

## 2026-12-30 Promote `cdn` and core M5 features to default; move `jxl` to opt-in; deploy all except `tdlib`/`turso`

**Decision** (the user, after M5 merge & Audit 3):
- **Partly supersedes the 2026-12-30 M5 opt-in default decision**: promote `cdn` (zero extra
  dependencies in `grammers-crypto` / `grammers-client`), `timed-ttl`, `contacts`,
  `scheduled-messages`, `bot-keyboards`, and `extended-profile` into `default` across
  `tgrs-engine`, `tgrs-tdlib` (except `cdn`), `tgrs-client`, `tgrs-app`, and all four frontends.
  All remain individually feature-gated so `--no-default-features` stays slim.
- Move `jxl` (`jxl-rs`, ~2.6 MB binary overhead) out of `default` to opt-in alongside
  `tdesktop-theme`, `tdlib`, and `turso`.
- `.github/workflows/deploy.yml` builds release binaries with `--features jxl,tdesktop-theme`
  (all features enabled except `tdlib` and `turso`).

**Why**: the five M5 core features and `cdn` add negligible compile/binary overhead once merged and
are expected out of the box, whereas `jxl` adds ~2.6 MB for a niche upload conversion; shipping
release binaries with all features except `tdlib` and `turso` gives prebuilt users full
functionality without C++ TDLib or experimental Turso dependencies.

## 2026-12-30 Two looks from one `theme.toml`: `base` and parts (`#81`-`#85`)

**Decision** (the user, QA selector): the look of 0.5.0 stays the default, and Telegram Desktop's
is an alternative chosen by `theme.toml` alone. `base = "tdesktop"` lays
`assets/themes/tdesktop.toml` under the user's file. That file may only hold entries any theme
can have: whatever tells the looks apart is an entry of its own (`[sign_in]`, `[forms]`, `[qr]`,
tokens), never a check for the base's name. On the start page and in QR codes tgrs draws a mark
of its own, a speech bubble with a "t", which `[sign_in] logo` replaces.

**Why**: one line gives all of it, and every part can be mixed. A wrong entry in the user's file
costs that entry, and the base's stays. Telegram's plane is a trademark an unofficial client must
not use.

**Alternatives**: only parts, with the look as an example file to copy (stale after every update);
only a switch (nothing can be mixed).

**Decided on the way**: the wording belongs to the layout (`page` says "Your Phone Number" and
"Next"), for the texts describe what is around them. The order QR code first, number second is no
entry: with `tgrs-engine` it is so in both looks, and TDLib can't leave a QR code. A frontend that
can't draw an entry yet keeps the default for it: GPUI and Xilem have only the card. The way back
belongs to the layout too: on the page it is number, code, start page, as they came. For
`start_at_once` the engine tells that its database holds no session before it reaches Telegram
(`Authenticator::sign_in_needed`); without that, everybody who is signed in would see the start
page for a moment at each start.

## 2026-12-31 `"system"` in `[fonts] fallback`: letters nobody named a font for (`#98`)

**Partly supersedes** "`gui.fonts_fallback`: only the fonts the settings name" (2026-12-23).

**Decision**: `system` among the names of `[fonts] fallback` stands for any other font of the
system, looked for only when a character is in none of the named ones. It is in the default list,
so Japanese or mathematical letters are no longer empty boxes; a theme that lists the names
without it has what was decided on 2026-12-23. **Why**: the empty boxes were reported as a
defect (`#98`), and what was to be saved with them is little when a font is only loaded for a
character that needs it. In `tgrs-rune` with a chat that has both kinds of letters: 36 instead of
35 MB of its own memory, 232 instead of 225 MB of mapped files, 1.0 instead of 0.9 seconds of
CPU time until 4 seconds after the start (debug build, 1494 fonts installed). `tgrs-xilem` still
gives Masonry every font itself, so that none made of pictures gets there: the system's font for
each of 34 scripts and the one for mathematics, for 0.05 seconds more. **Alternatives**: a list
of fonts for each script in the default theme, which would name fonts most systems lack.

## 2026-12-31 What tells the looks apart in the main window (`#88`-`#105`)

**Decision** (the user: "the theme should be controlled wholly by the theme file"): every
difference is an entry of `theme.toml` that comes together with what it changes, as decided for
signing in. A number or a color is a token, and `0` or `#00000000` stands for "none" or "as
usual"; something that is there or not, or in another place, is a word in the section it belongs
to (`[chat] time = "inline"`, `[menus] main = "page"`, `[chat] media = "edges"`). A token whose
default is another token follows it, so a theme that changes only that one keeps what it had.

**Decided on the way**:
- Night has no pattern behind the messages (`#94`): its background is one pixel of `#0e1621`.
- The icons are drawn for tgrs, in the size and the place of Telegram Desktop's.
- What costs a request is only asked for where it is shown: the counts of shared media for
  `[panels.info] profile = "sections"`, a call with a code for `[sign_in] layout = "page"`.
- Pinned messages that somebody hides stay hidden while tgrs runs. Telegram Desktop keeps that in
  its own settings; tgrs has no place for what isn't a setting.
- A picture that goes to the edges of its bubble has no line that says what it is (`📷 Photo`),
  and the text to select is counted without it.
- Before anybody has signed in, Settings opens the files of the settings and the theme.

**Alternatives**: one switch for all of a screen, which can't be mixed; checks for the base's
name, which would make the built-in theme something nobody else can write.

## 2026-12-31 Masonry's test harness for the screens of `tgrs-xilem` (`#81`)

**Decision**: the tests of `tgrs-xilem` lay out the whole app in Masonry's own harness
(`masonry` with its `testing` feature, a dev-dependency from the same commit as `xilem`), and
type and click through it. **Why**: that text stays inside of what it is in, or that a password
isn't readable, can only be seen in the widgets; `tgrs-rune` is tested the same way, in Rune's
headless runtime. The harness's text is in a font that comes with it, so a test sees the same on
every system. **Alternatives**: only testing the functions under the views (they had none of
the bugs), screenshots (another font moves them). **Cost**: `masonry_testing`, `oxipng` and
`libdeflate` (which needs a C compiler) when the tests are built; nothing in the program.

## 2026-12-31 A font of dots for passwords in `tgrs-xilem` (`#81`)

**Decision**: a password is typed in a font in which every character is the same dot
(`crates/tgrs-xilem-ui/assets/dots.ttf`, 712 bytes, made by `dots.py` beside it). **Why**:
Masonry's text box can't hide what is typed, and showed it. With a font the caret, the
selection and a long password's end are where they belong, with no code of ours. **Alternatives**:
dots over a text of no color, which only fit letters of one width; a text box of our own.
**Cost**: unlike in `tgrs-rune` and `tgrs-gpui`, a password can still be copied out of the field,
and a screen reader is given its text.

## 2026-12-31 `tgrs-xilem` draws SVGs as lines and areas (`#81`)

**Decision**: icons, QR codes and the clouds of the start page are drawn by a widget of
`tgrs-xilem-ui` (`icons::drawing`) that gives Masonry the paths of an SVG. **Why**: Masonry's
own SVG widget is a picture with one pixel for each logical one, which is blurry on every screen
that has more. **Alternatives**: that widget with a picture of twice the size, which takes
four times the memory and is only right for one scale. **Cost**: gradients, pictures and masks in
an SVG aren't drawn; only a theme's `logo` can have them, and it keeps Masonry's widget.

## 2026-12-31 One set of sizes for the main window of every GUI (`#89`-`#105`)

**Decision**: the main window of `tgrs-gpui` and `tgrs-xilem` takes its sizes from the tokens
`tgrs-rune` has, also where their default look was a few pixels different: lines as high as
the font has them, rows, folders, buttons, margins and what is in a message. **Why**: a
`theme.toml` then means the same in each GUI, and its defaults, which `examples/theme.toml`
lists, are true for all of them. **Alternatives**: defaults for each frontend, which keep these
pixels and need a second set of tokens; sizes of their own in the code, which no theme can
change. **Cost**: the default look of these two moves by some pixels, towards that of
`tgrs-rune`.

## 2026-12-31 `tgrs-xilem` draws the pictures in fonts as images (`#81`)

**Decision**: the renderer Masonry draws with is `emoji::Renderer`, which hands everything to
`imaging_vello_gpu` as it is, except the signs of fonts that hold pictures (`CBDT` or `sbix`
tables and no `COLR`): their pictures are read with `skrifa` and `png` and drawn as images, halved
until they are less than twice as large as they are seen. A text of no color draws nothing.
This takes back "tgrs-xilem leaves out fonts made of pictures" of 2026-12-28. **Why**: Noto
Color Emoji is the font for emoji of most Linux systems, and every emoji was an empty box,
the reactions in the menu of a message as well. Here it works for all text at once, also
that of Masonry's own widgets, and the hidden emoji of a spoiler stay hidden. **Alternatives**:
drawing them in our own text widgets, which leaves out the text boxes; classic Vello and a
fork of `imaging_vello_gpu`, as before. **Cost**: two crates in the manifest that Vello brings
anyway (`png`, and `skrifa` in its version), `imaging_wgpu` for the names of the types, and at most
1024 small pictures in memory. **To go** when `imaging_vello_gpu` draws them itself.

## 2026-12-31 `tgrs-gpui` gives GPUI a font of emoji with an "m" (`#81`)

**Decision**: GPUI gets a copy of the system's font of emoji in which the sign of `©` is that of "m"
(`design::emoji`). **Why**: GPUI leaves out every font asked for that has no "m", and then looks for
emoji itself, in fonts of text first: `❤` and `😂` were drawn with DejaVu Sans, in one color, beside
others in color. **Alternatives**: a patched copy of `gpui_renderer_wgpu` in `patches/`, which is
thousands of lines for one; a font of emoji that comes with tgrs, which isn't the system's.
**Cost**: the copy is in memory (11 MB for Noto Color Emoji). **To go** when GPUI falls back to
fonts without letters.

## 2026-12-31 Voice messages keep their waveform

**Decision**: `Media::sound` has the title of a song and the waveform of a voice message, which
both backends get from Telegram, unpacked into a byte for each of its values. It is one pointer,
since media is part of commands that are to stay small. **Why**: Telegram Desktop shows the
waveform in place of a name. **Alternatives**: reading it from the sound itself, which has to be
downloaded and decoded for that. **Cost**: `base64` in `tgrs-tdlib` as well, which gets the waveform
as text; `tgrs-engine` has it already. Messages stored before this have none, until they are
fetched again.

## 2026-12-31 Files, small pictures and what floats without a bubble (`#88`-`#105`)

**Decision**: each is a word of `[chat]` or `[chat_list]` with the look of 0.5.0 as its default
(`files`, `amounts`, `bare`, `media`), drawn by all three GUIs at once.

**Decided on the way**:
- The small blurred pictures that come with messages are kept by their content, not by the
  number of the message: numbers are only unique within a channel or a supergroup, and the
  chat list shows pictures of many chats side by side.
- With `files = "circle"` the files of an album are rows with their own text; an album that has
  photos too keeps its tiles.
- Which characters are emoji is a table of ranges in `tgrs-app`
  (`session::view_model::message::emoji`), not a crate: the question is only whether a message is
  one to three of them and nothing else, and a wrong answer costs its size.
- A video message without a picture stays a file, for a circle with nothing in it says nothing.

**Alternatives**: moving stickers and emoji, which need a player of their animations in each
toolkit.

## 2026-12-31 Buttons of bots, selected messages and the corner of a chat

**Decision**: `[chat] bot_buttons`, `selection`, `selection_bar` and `corner_buttons`, each with
the look of 0.5.0 as its default. What is on a button is told by the session, so that the GUIs
only draw it.

**Decided on the way**:
- What is in a selected bubble takes its colors from a second palette (`in_message`), so that
  whatever a message can hold, today or later, is colored without knowing of it.
- `selection_bar = "filled"` has no button to copy the texts, as Telegram Desktop has none;
  `Ctrl+C` does it in both looks.
- In both looks a press on a message while others are selected selects it, also on its text, its
  picture or its file; links, quotes, reactions and buttons still do what they do. An album is
  selected as a whole, for it is one row; the terminal shows its messages one by one and marks
  them so.
- `tgrs-rune-ui` turns on Rune's feature `css-grid`, for rows of equally wide buttons. Without it
  Rune stops with a panic at the first grid; columns of our own would have to measure every text.

## 2026-12-31 Animated stickers are drawn by a crate of our own

**Decision** (the user's choice in the QA selector): a new crate, `tgrs-lottie`, draws the frames
of `.tgs` stickers in pure Rust. Only `tgrs-app` uses it. It reads JSON with `serde_json`,
unpacks with `flate2` and draws on `tiny-skia`; all three were in `Cargo.lock` before, so nothing
is added to what is built but the crate itself.

**Measured** on the 125 `.tgs` files in the sources of Telegram Desktop, six frames of each at
256 × 256, against its own engine (its fork of rlottie, built from source): the mean difference
over gray is 0.3 of 255 for the median file and over 3 for two. Those two are bugs of rlottie
that depend on which frame was drawn before, and its rounding. A frame takes 0.4 ms (median) to
5.6 ms (release).

**Alternatives**, on the same files:
- `rasterlottie` 0.3: refuses 14 of them and panics on 2; holes in shapes are filled, some
  gradients and trimmed lines are wrong.
- `velato` 0.13: refuses 29; 60 of the 94 others differ by more than 1, 29 by more than 3.
- rlottie or ThorVG through C++: exact, but every build would need a C++ compiler, and code
  without memory safety would read files that anyone can send.

**Decided on the way**:
- What a sticker looks like is what Telegram Desktop shows, also where its engine is not exact:
  the first step of opacity of a gradient at or after a color has no place of its own there.
- What the rules for stickers forbid is not drawn: merged paths, effects, expressions, texts,
  pictures, solids, stars, repeaters, turns out of the plane.
- The work for one frame has a limit in steps that also count the area that is painted, for a
  composition that contains itself needs few layers to paint without an end. The largest sticker
  of Telegram Desktop takes 2,700 steps of 20,000.
- `tiny-skia` is optimized in dev builds, as other libraries that draw are.

## 2026-12-31 Stickers and GIFs move by one player, and videos through `ffmpeg`

**Decision**: `tgrs_app::player` prepares every frame, in a thread for each sticker or GIF that is
on the screen, and gives it to the toolkit when it is due. Videos (GIFs as Telegram sends them,
and video stickers) are decoded by the installed program `ffmpeg`, which writes its pictures into
a pipe; without it they stay still (both the user's choice in the QA selector). Only stickers and
GIFs move by themselves, not video messages and not videos (the user's choice too).

**Why**: the three toolkits play different files at different rates, or none; so it is the same
in all of them. `ffmpeg` was used before, but it converted each GIF into an animated WebP file
of 12 frames a second first, with a cache of its own, and nothing moved until that was done.

**Alternatives**: decoders in the program (`ffmpeg-next`: a C library to link and headers to build
with; `openh264` and `vpx` crates: C code too, and one for each format); GStreamer (several
plugins, each of which may be missing).

**Decided on the way**:
- Frames are due on a beat of 1/60 second that is the same for everything that moves, so a window
  with twenty stickers is still drawn once per frame. A sticker that is late leaves frames out.
- `ffmpeg` gives 60 pictures a second and those that are the same are shown as one: so a GIF keeps
  its own rate and nothing has to ask for it.
- The frames of a short video are kept in memory, packed, up to 4 MiB for each; then `ffmpeg` ends
  after decoding it once. No more than six run at the same time.
- A file comes from anyone. What it is is told from its first bytes, and `ffmpeg` is told to read
  it as that (`-f mov` or `-f matroska`) and to open nothing but files, for some of the formats it
  knows are lists of other files and addresses.
- VP9 with transparency needs the decoder `libvpx-vp9`: `ffmpeg`'s own shows a black square
  around the sticker. An `ffmpeg` built without it leaves video stickers still.
- As in Telegram Desktop, nothing moves in a window that isn't active, nor in the chat while a
  panel is over it.

## 2027-01-01 Theme extras: `[[decorations]]` via `player`, `[icons] dir`, and opt-in `theme-sounds` (`rodio`)

**Decision** (the user, QA selector):
- Merge and complete the theme extras on `feat/m9-ui-parity` matching the layered `base`-theme
  and `tgrs_app::player` architecture:
  1. `[[decorations]]`: up to 16 click-through overlays per theme (`target`: `chat`/`chats`/
     `folders`/`window`; `layer`: `behind`/`above`; `anchor`: corners/`center`/`fill`; `fit`;
     `size`; `offset`; `opacity`) drawn across `tgrs-rune`, `tgrs-gpui`, and `tgrs-xilem`.
     Animated files (`.gif`, `.tgs`, `.webm`, `.mp4`) reuse `tgrs_app::player` (`Stage`) so they
     animate identically across all three GUIs, with static decoding for still pictures or when
     `playback` is disabled.
  2. `[icons] dir = "./icons"`: extends `[icons]` to auto-load any `<name>.svg` matching a
     built-in `Icon` name from a directory before applying explicit per-icon overrides, keeping
     `own`, `line_width`, and icon aliasing intact across all three GUIs.
  3. `[sounds]`: directory (`dir = "./sounds"`) and/or per-event audio overrides (`receive`,
     `send`, `mention`, `click`, or `"none"` to mute an event from `dir`, bounded to 4 MiB,
     WAV/OGG/FLAC/MP3) with `volume` (`0.0..=1.0`), played behind opt-in Cargo feature
     `theme-sounds` (off in `default`, enabled in `.github/workflows/deploy.yml`) using `rodio`
     (MIT OR Apache-2.0, restricted to `tgrs-app`). When `[sounds]` plays a `receive` or
     `mention` sound, the OS notification daemon sound is suppressed for that alert to avoid
     double-chimes; silent messages and muted chats stay silent.

**Why**: reuses the shared frame player already wired into all three GUIs, keeps minimal and
default builds free of audio dependencies, and lets themes ship drop-in icon/sound packs and
animated overlays (e.g. spinning busts or tiled scanlines) purely from `theme.toml`.
**Alternatives**: toolkit-specific GIF playback (inconsistent across GPUI/Xilem), raster icon
packs (diverges from monochrome tinted SVG pipeline), or spawning OS CLI audio players.

## 2027-01-02 What was left of the look of Telegram Desktop

**Decision**: what differs between the two looks stays an entry of `theme.toml`, and when something
comes and goes is told by the session, not by a toolkit.

**Menus and questions**:
- `[menus]` lists the entries of each menu in their order; one that isn't listed isn't shown. So
  the order is the theme's, and what an entry does is the session's. The reactions in the strip
  are seven that don't change: Telegram's list of the top ones isn't read yet.
- `confirm = "box"` is a question of the session. While it is open, `Enter`, `Space` and `Esc`
  are its keys in all GUIs, whatever had the focus.
- "Forward" and "Delete" in the menu of an album ask for all of its messages.

**Files and pictures**:
- Which files are on the disk is known by the store, not asked of the disk for each frame.
- A press on the ring of something that is loaded stops that.
- A blurred preview is a JPEG of 160 pixels at its longer side, made once. One that is
  see-through stays as it came, for a blur has a dark edge there.
- The messages of an album at the end of a chat are asked for once per album and only when it is
  in view: the chat list knows one of them.
- A voice message that was heard has no dot any more, and in channels there is none after a week,
  as in Telegram Desktop. Telegram isn't told that it was heard.
- Selected stickers are colored; large emoji only in Xilem, for Rune and GPUI can't color the
  letters of a font with colors of its own.

**What moves**:
- `[motion] chat`: Rune moves things by itself. GPUI and Xilem move nothing, so `Sliding` in
  `tgrs-app` tells both where everything is at a time, and one test covers it.
- The time of a frame in Xilem comes from a widget (`frames`), for only widgets hear of frames.
- Less motion: Rune and GPUI ask the desktop themselves, Xilem through the portal
  (`tgrs-linux`, `ashpd` with `settings`). On Windows nothing asks yet.
- Pages of signing in that have fields leave at once: a field that slides out would still have
  the focus.

**The buttons at the corners of a message** (`[chat] beside`):
- `session::pointed` holds which message the pointer is over and since when, with the times of
  Telegram Desktop: 300 ms until the button to react comes, 300 ms until both go, 50 ms after
  the pointer has left the reactions. All three GUIs only tell it what the pointer is over.
- They are over other messages. Rune has `raise` for that; GPUI gets the atom `above`, which is
  `deferred` but ends where the list does; in Xilem they are in a layer over the whole list
  (`over`), for an older row is painted over a newer one there. A bubble tells that layer where
  it is in the window.
- Xilem looked every 120 ms whether it was time for something. After a move of the pointer it
  now asks to be told at the time itself.

**Cost**: playing stickers and GIFs that are in view takes, in milliseconds of one core per
second (release without LTO, no window that is seen): Rune 48 to 220, GPUI 110 to 302, Xilem 166 to
326, and 0 to 4 when nothing moves.

## 2027-01-03 Where chats are in their list

**Decision**: `tgrs-engine` numbers the places of chats as TDLib does (`order`): the time of the
last message times 2^32, and for a pinned chat a time that no message has.
**Why**: there were two ways before. A chat that came with the list had the seconds of its last
message, one with a new message 2^32 times that, and a pinned one 2^40, so every new message went
over the pinned chats, and after a start the chats of the last time over those of today.
**Price**: a place that an older version saved is counted anew when it is read from the database.

## 2027-01-03 The pictures of emoji fonts are read by `image`

**Decision** (the user's): `tgrs-xilem` has no `png` of its own any more; `image`, which reads all
other pictures there, reads those in fonts too.
**Price**: `image` is in a build without `media-preview` as well.

## 2027-01-03 Animated stickers are drawn by `vello_cpu`

**Decision** (the user's idea, after measuring): `tgrs-lottie` draws on `vello_cpu` 0.5, no longer
on `tiny-skia`; its points and matrices are those of `kurbo`, which comes with it.

**Measured** on the same 125 stickers as before, six frames of each (release, one core with AVX2):

| | `tiny-skia` | `vello_cpu` |
| --- | --- | --- |
| a frame at 256 × 256, median, mean and worst | 0.70, 1.03, 5.9 ms | 0.17, 0.27, 1.7 ms |
| a frame at 128 × 128, median, mean and worst | 0.30, 0.46, 2.6 ms | 0.09, 0.15, 1.3 ms |
| difference from Telegram Desktop's engine, median and mean, of 255 | 0.22, 0.33 | 0.23, 0.31 |
| files that differ by more than 1, by more than 3 | 6, 0 | 5, 0 |

It is faster for each of them. `tiny-skia` uses only what every processor has; `vello_cpu` looks
at what this one can do.

**Files made to do harm**: a circle a million wide, a million percent large, stopped `tiny-skia`
with a panic, and a line around it took 2 s. `vello_cpu` has a panic of its own for curves that
large. So nothing farther than 100,000 pixels from the picture is drawn, and the dashes of a line
count as work of the frame. 170,000 stickers with wrong numbers in them (500,000 frames) gave no
panic and no frame over 100 ms; the worst that was put together by hand takes 190 ms at 512 × 512.

**Price**: `tgrs-rune` has six more crates than before (ten come, four go), `tgrs-gpui` six;
Xilem had them all.

## 2027-01-03 The wave of a press

**Decision**: `[motion] press = "ripple"` makes a wave in what is pressed, as in Telegram Desktop
(`Ui::RippleAnimation` and the sizes and colors of its styles): a circle that grows in 650 ms from
the pointer to the farthest corner and fades in 200 ms once the button is let go. It is part of
`base = "tdesktop"`; by default a pressed button is only a little darker, as before. The keys
make none, and who wants less motion sees it whole at once and gone at once.

Each design system has an atom for it, `ripple`, for none of the three has one:

- **Rune** builds what it draws anew each time, so the waves are kept beside it, by the path of
  their button.
- **GPUI** clips only to rectangles, so the circle is cut to the round button as a polygon.
- **Xilem**: Masonry's button draws nothing between its background and what is in it, so
  `tgrs-xilem-ui` has a button of its own, `push_button`, with the same properties.

**Left out**: links, emoji and reactions to choose from, pictures and files have no wave.
Telegram Desktop's have none either, or it wasn't found in its sources.

## 2027-01-03 The frame of the window

**Decision**: `[window] frame = "own"` lets the three GUIs draw the bar at the top of the window,
as Telegram Desktop does (`Ui::Platform::DefaultTitleWidget`): 24 pixels high, with buttons to
minimize, maximize and close at its right, and another color while another window is used. It is
part of `base = "tdesktop"`; by default the desktop draws the frame, as before. An entry of the
theme and no Cargo feature, for the theme alone says what tgrs looks like.

- **Who decides**: on Linux the program can only ask. A desktop that draws the frame all the same
  (a tiled window in Sway) leaves no bar by tgrs, and there never are two. macOS keeps its own
  frame, as Telegram Desktop does there.
- **Rune** takes it when the window opens, so a change of the theme needs a new start. It draws
  corners of 10 points and no shadow.
- **GPUI** changes it at once, but on Windows with a new start. The shadow, the line around the
  window and the edges to size it by are gpui-component's. GPUI clips only to rectangles, so the
  panels at the bottom have round corners of their own. Where the desktop leaves the frame to
  the programs (GNOME), the bar is there in any case, for the window had none before.
- **Xilem** changes it at once. winit has no shadows, so there is none, and the edges to size it by
  are 5 pixels inside of the window. The corners are round, 6 pixels as in Telegram Desktop, if
  the theme had that when the window opened: only then may it be transparent. Masonry tells its
  widgets nothing of the window, so the event loop asks winit after each change and sends that
  to the app.

**Left different**: the buttons are always at the right, where Telegram Desktop follows the
desktop's settings, and their drawings are tgrs's own. Tried in Sway
and COSMIC on Wayland, and not on GNOME, X11 or Windows.

## 2027-01-03 What the animated stickers were compared with

The entries above call rlottie the engine of Telegram Desktop. It was that; the sources of today
build [tlottie](https://github.com/dkaraush/tlottie), a newer one in Rust, instead. The numbers
are right, but they say how far the pictures of `tgrs-lottie` are from those of rlottie. They
were not compared with tlottie's.
