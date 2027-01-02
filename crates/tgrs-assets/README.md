# tgrs-assets

What every frontend of tgrs draws with, whatever its toolkit.

- **Layer**: Resources (`crates/README.md`).
- **Depends on**: no workspace crates; restricted library: `serde_json`.
- **Owns**: `Icon` (an SVG, and a character for a terminal) and `Tokens` (colors and sizes, in
  the user's font size and density) and the `THEMES` that a `theme.toml` can be based on, from
  the repository's [assets/](../../assets/), built into the binary; and `fonts` (feature `fonts`), which finds the files of the fonts the settings
  name, and with `system` among the names those of the letters that none of them has.
