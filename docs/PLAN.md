# Plan: tgrs

## Goal

Bring tgrs onto the layered architecture of [ARCHITECTURE.md](ARCHITECTURE.md) (§0,
"Migration pending") without changing anything a user sees: the same screens cell for cell
and style for style, the same keys, config, files and exit codes. Done when §0 lists no
pending item and `scripts/gates.sh`, with the `crates` gate, passes.

## Decisions

Asked (the user, 2026-12-05, QA selector): the full migration, not boundaries only;
dependencies to their latest versions, majors included; dependabot groups all updates
into one pull request.

Chosen (details in [DECISIONS.md](DECISIONS.md)):

- `tgrs-tui-ui` holds the look: `tokens/` (the highlight groups and the theme's styles by
  group, with the defaults; `config.toml`'s theme overrides them), atoms and molecules
  from plain values, and the two widgets built on restricted libraries: the image preview
  (`ratatui-image`) and the file explorer (`ratatui-explorer`).
- The loop takes its key source and clock as ports (`Events`, `Clock`); the components
  that read the time (the status message's expiry, the chat's activity line) get it from
  the loop.
- Each component becomes a screen: `screens/<name>/` with its state and keys (`mod.rs`), a
  `view_model/` built from the state and the store, and a `view/` that draws only the view
  model. Pieces that know the domain and appear in several screens (a message, the reply
  line) become `widgets/`. The component tests move to sibling `tests.rs` files and split
  by layer as their screen does.

## Interface

Unchanged: [README.md](../README.md), [docs/USAGE.md](USAGE.md).

## Architecture

| Crate | Module | Responsibility |
| ----- | ------ | -------------- |
| libtgrs | as today | The Telegram client on TDLib, the store, the model |
| tgrs-tui-ui | `tokens/` | Highlight groups, the theme (styles by group) and its defaults |
| tgrs-tui-ui | `atoms/`, `molecules/` | Plain-value pieces: a titled pane, a hint line, a list popup, a text input, the image preview, the file explorer |
| tgrs | `ui/` | The loop over `Events` and `Clock`; input |
| tgrs | `screens/<name>/` | One per component today: state + `view_model/` + `view/` |
| tgrs | `widgets/<name>/` | Domain pieces shared by screens: a message, the reply line |
| tgrs | `app/`, `settings/`, the integrations | As today; settings build the theme's tokens |

**Crate rules**: [CRATES.md](CRATES.md) as agreed; no change.

## Risks and unknowns

| Risk | Check | Decides |
| ---- | ----- | ------- |
| The split changes what a screen draws | A scratch golden test driving the whole `Tui` through scripted keys and actions over a populated store, at 3 sizes, every frame's cells and styles, before and after each step; the 308 component tests | Nothing ships until they're identical |
| The real app can't be driven without a Telegram account | The golden covers the screens from the store; the binary is run without a terminal and to the login screen | What isn't covered is said in the report |

## Milestones and steps

### 1. The layered architecture

- [x] 1.1 Dependencies updated (ratatui-image 12), dependabot grouped (6e9cc45).
- [x] 1.2 Workspace lints; public items documented; module folders, the component tests
      as sibling `tests.rs`; crate READMEs.
- [x] 1.3 `tgrs-tui-ui`: tokens, atoms, molecules, the preview and the explorer; tgrs
      draws with them. Done when the golden is identical.
- [x] 1.4 The loop over `Events` and `Clock`; no component reads the clock.
- [x] 1.5 The screens: state, view model, view; the shared widgets. Done when the golden
      is identical.
- [x] 1.6 The template's scripts and the `crates` gate in CI; AGENTS.md's commands; §0's
      Migration pending emptied.

## Verification

The golden at every step, `scripts/gates.sh` at every commit, and `scripts/stress.sh 20`
before the last.

## Progress

- 1.1 6e9cc45: ratatui-image 11 → 12 with no code change; the lockfile.
- 59707fb (found by the golden): hints named one of several keys in the hash map's order,
  so the Privacy title said "Enter" or "Space" from run to run; the keys come sorted.
- 1.2: `missing_docs` warns and `unsafe_code` is denied in the workspace (allowed at
  `client::execute`'s FFI call); the 645 undocumented public items found at every feature
  level documented, except 9 clap prints in `--help` (DECISIONS.md); 74 single-file modules became folders, the component tests moved from
  `ui/tests/<x>.rs` to `ui/<x>/tests.rs` and 15 blocks of the parents' `tests.rs` to their
  modules (548 tests before and after); crate READMEs. Golden and `--help` identical.
- 1.3: `tgrs-tui-ui` with `tokens` (groups, theme: defaults, links, borders), `atoms`
  (`pane`, `image`) and `molecules` (`popup_list`, `explorer`), 21 tests of its own; tgrs
  keeps `theme.toml`'s overrides (`settings::theme::resolve`), mouse input on lists
  (`ui::mouse`) and the preview cache, and maps keys to the explorer's as ratatui-explorer
  did. `image` added to the crate's row in CRATES.md (DECISIONS.md). The golden, now with
  the file explorer (baseline re-recorded from step 1.2's commit), is identical but for the
  explorer's working directory, which differs between the two trees.
- 1.4: `ui::clock` (`Clock`, `SystemClock`, `ManualClock`) in the app context, which the
  status bar, the chat's activity line and the typing notice read; `ui::events::Events`,
  which `TuiBackend` implements and the loop and key sequences read. New tests: a status
  message expires at 5 s, not at 4.999; key sequences complete, drop other keys, and give
  up at the first key after 2 s (`as_secs() > 1`, as before; it still waits for that key).
  Golden identical.
- 9dec258 (found by the gates): the editor tests' fake editor was executed right after it
  was written, and failed with "Text file busy" when another test forked meanwhile (2 in
  144 parallel runs); it runs through `sh` now (0 in 240).
- 1.5, 200359b: the components moved to `screens/`, the message lines to `widgets/message/`.
- 1.5, list popups: the ten popups that are one popup list split into state (`mod.rs`),
  `view_model::build` (to `popup_list::Props`, with the wording helpers it alone used) and
  `view::draw`; 27 view model tests and 10 view tests. Golden identical.
- 1.5, the bars and find chat: title bar, reply line, status bar and find chat split; their
  view models carry the wording and the kind of each part, their views pick the styles;
  each `mod.rs` starts with its sketch. The status bar's message expiry is a state method
  its `draw` calls first, as before. Golden identical.
- 1.4, missed then: timestamps were formatted against today's date read from the system
  inside libtgrs. `Clock::today` gives the day (`ManualClock::on` fixes it); the chat
  list, the topic list, the search overlay and the message widget format with libtgrs's
  `format_*_on` and the context's day. New test: a message's time reads "Yesterday" by the
  clock's day; it fails with the system's day.
- 1.5, `widgets/list_row`: the chat, archive and topic rows as `Props` (plain values),
  `chat_props`/`topic_props` (from the entry, the store and the day) and `render` (the
  layout by width, the styles); the 12 row tests moved to the widget, unchanged but for
  the calls. Golden identical.
- 1.5, the list panes: the chat list, the archive and the topic list split; their view
  models are `list_row::PaneProps` (the chat list's with its search bar), drawn by
  `list_row::render_pane`. The chat list still lays out only the rows it can reach, from
  `view::rows_area`. Golden identical.
- 1.5, the leader menu, report, forward and the profile editor split: the leader menu's
  two-column layout and the report's message popup moved to their views; the wording
  (titles, hints, the forward option, field labels) to their view models. Golden
  identical.
- 1.5, the profile popup and the command guide split: the profile's title and fields,
  and the guide's lines with how each reads (heading, note, code), in their view models;
  the label column, wrapping and scrolling in their views. Golden identical.
- 1.5, the search overlay split: the boxes' titles, the query and a line per result (time,
  one-line preview) in its view model; it had no tests, and has 3 now. The golden opens it
  empty only; the result lines are covered by the new tests. Golden identical.
- 1.5, `widgets/message`: the chat's message as `Props` (date line, unread divider, author
  line, reply, media label, text, reactions, card) from `props` and drawn by `render`; the
  pinned popup's message in full as `FullProps`/`full_props`/`render_full`. 5 new tests.
  A second scratch golden (replies in and out of the chat, to a story and to a message not
  loaded, edits, read receipts, pins, reactions, the pinned popup paged) is identical to
  the previous commit's, as is the first.
- 1.5, the pinned messages popup split: which of how many, the heading, the message's
  `FullProps` and the keys in its view model; it had no tests, and has 3 now. Both goldens
  identical.
- 1.5, `attachment` moved from `screens/` to the integrations: it draws nothing, and reads
  the clipboard and the file system.
- 1.5, the file explorer split: the title, the selection and the keys in its view model;
  the view draws them around the explorer molecule, which keeps its own state. Both
  goldens identical.
- 1.5, the sticker picker split: the tabs, the stickers' emoji, why there are none and the
  footer in its view model; the view's `layout` gives the parts' places (and the mouse's
  hit data), its `draw` the frame, tabs, grid and footer, asking the screen for each
  sticker's image through a callback, as the previews' cache is the screen's. The scratch
  message golden gained a sticker walk (tabs scrolled, a set loading, an empty set), its
  baseline recorded at the previous commit; both goldens identical.
- 1.5, the composer (`prompt_window`) split: its view model, built for the area as the
  text wraps to it, carries the title (mode, attached files, silent sending), the count
  and the rows in view as selected or plain runs with the cursor; the screen still tells
  the layout the extra rows. Both goldens identical.
- 1.5, the chat pane (`chat_window`) split: the selection's bookkeeping is a state method
  (`sync_selection`); the view model, built for the list's area, carries the title, the
  pinned strip and the reachable messages as `message::Props`; the view gives the areas
  and draws, returning each item's height and preview row, from which the screen draws
  the previews it caches. Both goldens identical; they show no image previews, which the
  screen's preview tests cover.
- 06e2926's message says the preview tests cover an item cut by the top of the pane; none
  did. New test: such an item's image is neither asked for nor drawn. Without the check in
  `draw_previews` it fails (the top row's subtraction overflows).
- 1.5, the root screen (`core_window`) split: its view model is the panes' sizes, its view
  the pure layout of their areas; it draws its children there and keeps the areas for
  click-to-focus. Both goldens identical.
- 1.5, done: every screen's `mod.rs` starts with its sketch (the 18 that lacked one, drawn
  from the golden's frames and the view models' wording); every `view/` and `view_model/`
  has tests; §0's UI item removed, and the data flow names `tgrs::screens` as the store's
  reader.
- 1.6: `scripts/` from the template; the crates job in `lint.yml`; release binaries
  stripped; §0 and AGENTS.md updated (CRATES.md's graph no longer calls `tgrs-tui-ui`
  planned). `scripts/stress.sh 20`: 5 binaries, 0 failures, each binary's tests in
  parallel, so CI's `--test-threads=1` (kept from the old CI) isn't needed; CI unchanged.

