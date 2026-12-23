# tgrs-egui-ui

The egui GUI's design system: the look and the reusable widgets, modeled on Telegram
Desktop. **No domain logic**: it depends on no workspace crate, and every widget takes plain
values, so it is tested on its own. The frontend (`tgrs-egui`) builds its screens from it.

May depend on: no workspace crate; restricted libraries: `egui`, `egui_extras`,
`image` ([crates/README.md](../README.md)).

| Level | Module | What |
| ----- | ------ | ---- |
| tokens | `tokens` | The design tokens, filled in by the frontend, and egui's style and fonts made of them |
| | `icons` | Draws the SVGs it is given |
| atoms | `atoms` | One widget per module, from plain values |
| | `message_text` | A message's styled text with links, spoilers and a selection |
| | `text_box` | Text boxes that hand out what is typed, and their selection in bytes |
| molecules | `molecules` | Widgets built from atoms, one per module |
| | `list` | A list of rows of any height that starts at its end and keeps its place |
