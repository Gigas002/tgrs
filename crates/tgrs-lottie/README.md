# `tgrs-lottie`

Draws the frames of Telegram's animated stickers (`.tgs`: a Lottie animation as gzipped
JSON), in pure Rust, on `vello_cpu`.

```rust,ignore
let sticker = tgrs_lottie::Animation::from_tgs(&bytes)?;
let rgba = sticker.render(0, 256, 256); // not premultiplied, 256 * 256 * 4 bytes
```

- It draws what Telegram's rules for animated stickers allow, as rlottie does, the engine that
  Telegram Desktop had before tlottie: shapes with fills, strokes, gradients, dashes and trimmed paths, layers
  with parents, masks, mattes and nested compositions. What the rules forbid and rlottie
  ignores is ignored here too: merged paths, effects, expressions. Texts, pictures, solids,
  stars, repeaters and turns out of the plane, forbidden as well, are not drawn.
- A sticker comes from anyone, so nothing in it makes this crate panic, fill the memory or
  draw without an end: the size of the file, the depth of its compositions, how far out a
  shape may be and the work for one frame have limits.
- It knows no Telegram, no files and no clock: bytes in, pictures out.
