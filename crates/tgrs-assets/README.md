# tgrs-assets

What every frontend of tgrs draws with, whatever its toolkit.

- **Layer**: Resources (`crates/README.md`).
- **Depends on**: no workspace crates; restricted library: `serde_json`.
- **Owns**: `Icon` (an SVG, and a character for a terminal) and `Tokens` (colors and sizes, in
  the user's font size and density) from the repository's [assets/](../../assets/), built into
  the binary; and `fonts` (feature `fonts`), which finds the system's fonts for toolkits that
  don't know generic families.
