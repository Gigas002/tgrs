# tgrs-ratatui-ui

tgrs's terminal design system, on `ratatui`: the look and the reusable widgets. **No domain
logic**: it depends on no workspace crate, and every widget takes plain values and the
theme, so it is tested on its own. The frontend (`tgrs-ratatui`) builds its components from
it.

May depend on: no workspace crate; restricted libraries: `image`, `ratatui`,
`ratatui-explorer`, `ratatui-image` ([crates/README.md](../README.md)).

Three levels, each built only from those below it (docs/ARCHITECTURE.md §4.1):

| Level | Module | What |
| ----- | ------ | ---- |
| tokens | `tokens::groups` | the highlight groups and border surfaces, with their `theme.toml` names |
| | `tokens::theme` | the built-in look (the terminal's own colours), link inheritance, border defaults: the `Theme` |
| atoms | `atoms::pane` | a pane's frame and title, the composer's frame, the selection marker, rows by position |
| | `atoms::image` | an image in the terminal's graphics protocol or half blocks (`image` feature) |
| molecules | `molecules::popup_list` | a centred list popup: keys, marker, disabled rows, scrolling |
| | `molecules::explorer` | the file explorer, keys as plain `Key`s |

Paths name the level (`tgrs_ratatui_ui::atoms::pane::block`); the crate root re-exports
nothing.
`theme.toml` is read by the frontend, which lays its overrides over
`tokens::theme::default_definitions`.
