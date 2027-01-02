# tgrs-xilem-ui

The Xilem GUI's design system, on `xilem` and `masonry`: the look and the reusable views,
modeled on Telegram Desktop. **No domain logic**: it depends on no workspace crate, and
every view takes plain values, so it is tested on its own. The frontend (`tgrs-xilem`)
builds its screens from it.

May depend on: no workspace crate; restricted libraries: `image`, `masonry`, `xilem`
([crates/README.md](../README.md)).

| Level | Module | What |
| ----- | ------ | ---- |
| tokens | `tokens` | The design tokens and Masonry's default properties (Telegram Desktop's Night theme) |
| | `tokens::font` | The fonts of all text, and one of dots for passwords (`assets/dots.ttf`, made by `assets/dots.py`) |
| | `icons` | Monochrome outline SVG icons and other flat drawings, as lines and areas: sharp on every screen |
| | `classes` | CSS-like class helpers for Masonry |
| | `coming` | What comes and goes by and by |
| atoms | `atoms` | One view per module, from plain values |
| | `bubble` | What a message is in: as wide as its content up to a width, with a corner of its own |
| | `push_button` | A button that can have a wave between its background and what is in it |
| | `ripple` | The wave a press makes in a button |
| | `pointer_area` | What the mouse does on an area with buttons in it, a message's row |
| | `focus` | Giving a text box the focus, and hearing of it |
| molecules | `molecules` | Views built from atoms, one per module |
