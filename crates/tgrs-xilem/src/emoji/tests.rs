use std::sync::Arc;

use tgrs_xilem_ui::tokens::font::DOTS_FILE;
use xilem::{
    Blob, Color,
    masonry::{
        imaging::{
            Brush, Composite,
            record::{Draw, Geometry, Scene},
        },
        kurbo::{Rect, Stroke},
        parley::FontData,
    },
};

use super::*;
use crate::test_support::PICTURES;

/// `ids` of the font `file`, 10 pixels apart.
fn text(scene: &mut Scene, file: &'static [u8], ids: &[u32], color: Color) {
    let font = FontData::new(Blob::new(Arc::new(file)), 0);
    let glyphs = ids.iter().zip(0_u8..).map(|(id, at)| Glyph {
        id: *id,
        x: f32::from(at) * 10.0,
        y: 5.0,
    });
    Painter::new(scene)
        .glyphs(&font, color)
        .font_size(16.0)
        .transform(Affine::translate((100.0, 200.0)))
        .fill_glyphs(glyphs);
}

/// What `vello_gpu` gets for `scene`.
fn drawn(scene: &Scene) -> Scene {
    let (mut source, mut signs) = (scene, Signs::default());
    let mut drawn = Drawn {
        source: &mut source,
        signs: &mut signs,
    };
    drawn.validate().unwrap();
    let mut got = Scene::new();
    drawn.paint_after_validation(&mut got).unwrap();
    got
}

/// The place and the opacity of an image.
fn image(draw: &Draw) -> (Rect, f32) {
    let Draw::Fill {
        transform,
        brush: Brush::Image(brush),
        shape: Geometry::Rect(shape),
        ..
    } = draw
    else {
        panic!("{draw:?} isn't an image");
    };
    (transform.transform_rect_bbox(*shape), brush.sampler.alpha)
}

/// The signs of a text.
fn signs_of(draw: &Draw) -> Vec<u32> {
    let Draw::GlyphRun(run) = draw else {
        panic!("{draw:?} isn't a text");
    };
    run.glyphs.iter().map(|glyph| glyph.id).collect()
}

#[test]
fn a_picture_of_a_font_is_an_image() {
    let mut scene = Scene::new();
    text(&mut scene, PICTURES, &[1, 2, 1, 4], Color::WHITE);
    let got = drawn(&scene);
    let [picture, others] = got.draws() else {
        panic!("{:?}", got.draws());
    };
    // 1/8 of an em after the second sign, 3/4 over the line, and an em wide
    let place = Rect::new(112.0, 193.0, 128.0, 209.0);
    assert_eq!(image(picture), (place, 1.0));
    // The outlines go on as they are; what can't be read is left out
    assert_eq!(signs_of(others), [1, 1]);
}

#[test]
fn a_faded_text_has_faded_pictures() {
    let mut scene = Scene::new();
    text(&mut scene, PICTURES, &[2], Color::WHITE.with_alpha(0.5));
    assert_eq!(image(&drawn(&scene).draws()[0]).1, 0.5);
}

#[test]
fn a_text_that_is_not_to_be_seen_draws_nothing() {
    // The sign of a colored font would be there all the same, in a spoiler that is still hidden
    let mut scene = Scene::new();
    text(&mut scene, PICTURES, &[1, 2], Color::TRANSPARENT);
    text(&mut scene, DOTS_FILE, &[1], Color::TRANSPARENT);
    assert!(drawn(&scene).draws().is_empty());
}

#[test]
fn everything_else_goes_on_as_it_is() {
    let mut scene = Scene::new();
    let rect = Rect::new(1.0, 2.0, 30.0, 40.0);
    let mut painter = Painter::new(&mut scene);
    painter.push_context("a window", None);
    painter.push_fill_clip(rect);
    painter.push_group(GroupRef::new().with_composite(Composite::default()));
    painter.fill(rect, Color::WHITE).draw();
    let stroke = Stroke::new(2.0);
    painter.stroke(rect, &stroke, Color::BLACK).draw();
    painter.blurred_rounded_rect(BlurredRoundedRect {
        transform: Affine::IDENTITY,
        rect,
        color: Color::BLACK,
        radius: 4.0,
        std_dev: 3.0,
        composite: Composite::default(),
    });
    painter.pop_group();
    painter.pop_clip();
    painter.pop_context();
    text(&mut scene, DOTS_FILE, &[1, 1], Color::WHITE);
    assert_eq!(drawn(&scene), scene);
}
