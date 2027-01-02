# tgrs-gpui-ui

GPUI design system for `tgrs-gpui`: tokens, SVG icon asset source, atoms, and molecules, on
[gpui-component](https://github.com/longbridge/gpui-component)'s buttons, text boxes, menus,
popovers, tabs and scrollbars.

- **Layer**: Design system (`crates/README.md`).
- **Depends on**: `gpui`, `gpui-component`, and `image` for the pixels of a picture, only — never any workspace crate or domain type.
- **Structure**:
  - `tokens/`: `palette/`, `size/`, `typeface/`, `control/`, `form/`, and `theme/`, gpui-component's theme made of them
  - `icons/`: SVG icon `AssetSource`
  - `atoms/`: `above/`, `avatar/`, `button/`, `dust/`, `frame/`, `label/`, `message_time/`, `notice/`,
    `picture/`, `qr_code/`, `reaction/`, `ripple/`, `selectable_text/`, `spinner/`, `switch/`, `tag/`,
    `text_box/`
  - `molecules/`: `beside/`, `bot_buttons/`, `bubble/`, `cells/`, `corner_button/`, `cover/`, `dialog/`,
    `file/`, `floating/`, `menu/`, `option_row/`, `pages/`, `photo/`, `profile/`, `reaction_strip/`,
    `row/`, `selection/`, `sliding/`, `steps/`, `strip/`, `title_bar/`
