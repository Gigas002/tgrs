# tgrs-gpui-ui

GPUI design system for `tgrs-gpui`: tokens, SVG icon asset source, atoms, and molecules, on
[gpui-component](https://github.com/longbridge/gpui-component)'s buttons, text boxes, menus,
popovers, tabs and scrollbars.

- **Layer**: Design system (`crates/README.md`).
- **Depends on**: `gpui` and `gpui-component` only — never any workspace crate or domain type.
- **Structure**:
  - `tokens/`: `palette/`, `size/`, `typeface/`, `control/`, `form/`, and `theme/`, gpui-component's theme made of them
  - `icons/`: SVG icon `AssetSource`
  - `atoms/`: `avatar/`, `button/`, `picture/`, `qr_code/`, `selectable_text/`,
    `spinner/`, `tag/`, `text_box/`
  - `molecules/`: `cells/`, `cover/`, `dialog/`, `row/`, `steps/`
