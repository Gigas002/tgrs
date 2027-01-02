# tgrs-rune-ui

The Rune GUI's design system: the look and the reusable elements, modeled on Telegram
Desktop. **No domain logic**: it depends on no workspace crate, and every element is made of
plain values, so it is tested on its own. The frontend (`tgrs-rune`) builds its screens from it
and adds what a press does.

May depend on: no workspace crate; restricted libraries: `rune`
([crates/README.md](../README.md)).

| Level | Module | What |
| ----- | ------ | ---- |
| tokens | `tokens` | The design tokens, filled in by the frontend |
| | `icons` | Draws the SVGs it is given |
| atoms | `atoms` | One element per module, from plain values |
| | `message_text` | A message's styled text with links and spoilers |
| | `ripple` | The wave a press makes in a button |
| | `text_box` | Text boxes over an editor of the caller |
| molecules | `molecules` | Elements built from atoms: message bubbles, rows of a list |
