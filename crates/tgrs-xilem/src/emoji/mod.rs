//! Draws the signs of fonts that hold pictures, such as Noto Color Emoji: `vello_gpu` can't,
//! and panics when it is asked to. On their way to it they become images.

use imaging_vello_gpu::VelloGpuRenderer;
use imaging_wgpu::{
    TextureRenderer, TextureRendererError, TextureViewTarget,
    wgpu::{Adapter, Device, Queue, Texture, TextureFormat},
};
use xilem::masonry::{
    imaging::{
        BlurredRoundedRect, BrushRef, ClipRef, ContextRef, FillRef, GlyphRunRef, GroupRef,
        PaintSink, Painter, StrokeRef,
        record::{Glyph, ValidateError},
        render::{
            ImageBufferFormat, ImageBufferTarget, ImageRenderer, ImageRendererError, RenderSource,
        },
    },
    kurbo::{Affine, Size},
    peniko::{ImageBrushRef, ImageSampler},
};

use self::signs::{Sign, Signs};

mod signs;

#[cfg(test)]
mod tests;

/// Draws a window with `vello_gpu`, and the pictures of fonts as images.
pub struct Renderer {
    inner: VelloGpuRenderer,
    signs: Signs,
}

impl TextureRenderer for Renderer {
    type TextureTarget = TextureViewTarget;

    fn create(
        adapter: Adapter,
        device: Device,
        queue: Queue,
    ) -> Result<Self, TextureRendererError> {
        Ok(Self {
            inner: VelloGpuRenderer::create(adapter, device, queue)?,
            signs: Signs::default(),
        })
    }

    fn supported_texture_formats(&self) -> Vec<TextureFormat> {
        self.inner.supported_texture_formats()
    }

    fn render_source_into_texture(
        &mut self,
        source: &mut dyn RenderSource,
        target: TextureViewTarget,
    ) -> Result<(), TextureRendererError> {
        let signs = &mut self.signs;
        self.inner
            .render_source_into_texture(&mut Drawn { source, signs }, target)
    }

    fn render_source_texture(
        &mut self,
        source: &mut dyn RenderSource,
        width: u32,
        height: u32,
    ) -> Result<Texture, TextureRendererError> {
        let signs = &mut self.signs;
        self.inner
            .render_source_texture(&mut Drawn { source, signs }, width, height)
    }
}

impl ImageRenderer for Renderer {
    fn supported_image_formats(&self) -> Vec<ImageBufferFormat> {
        self.inner.supported_image_formats()
    }

    fn render_source_into(
        &mut self,
        source: &mut dyn RenderSource,
        target: ImageBufferTarget<'_>,
    ) -> Result<(), ImageRendererError> {
        let signs = &mut self.signs;
        self.inner
            .render_source_into(&mut Drawn { source, signs }, target)
    }
}

/// What `source` draws, with images for the pictures of fonts.
struct Drawn<'a> {
    source: &'a mut dyn RenderSource,
    signs: &'a mut Signs,
}

impl RenderSource for Drawn<'_> {
    fn validate(&self) -> Result<(), ValidateError> {
        self.source.validate()
    }

    fn paint_into(&mut self, sink: &mut dyn PaintSink) {
        let signs = &mut *self.signs;
        self.source.paint_into(&mut Images { sink, signs });
    }

    fn paint_after_validation(&mut self, sink: &mut dyn PaintSink) -> Result<(), ValidateError> {
        let signs = &mut *self.signs;
        self.source
            .paint_after_validation(&mut Images { sink, signs })
    }
}

/// Hands everything on to `sink`, the pictures of fonts as images.
struct Images<'a> {
    sink: &'a mut dyn PaintSink,
    signs: &'a mut Signs,
}

impl PaintSink for Images<'_> {
    fn push_context(&mut self, context: ContextRef<'_>) {
        self.sink.push_context(context);
    }

    fn pop_context(&mut self) {
        self.sink.pop_context();
    }

    fn push_clip(&mut self, clip: ClipRef<'_>) {
        self.sink.push_clip(clip);
    }

    fn pop_clip(&mut self) {
        self.sink.pop_clip();
    }

    fn push_group(&mut self, group: GroupRef<'_>) {
        self.sink.push_group(group);
    }

    fn pop_group(&mut self) {
        self.sink.pop_group();
    }

    fn fill(&mut self, draw: FillRef<'_>) {
        self.sink.fill(draw);
    }

    fn stroke(&mut self, draw: StrokeRef<'_>) {
        self.sink.stroke(draw);
    }

    fn glyph_run(&mut self, draw: GlyphRunRef<'_>, glyphs: &mut dyn Iterator<Item = Glyph>) {
        // The signs with colors of their own don't ask how the text is painted
        let alpha = match draw.brush {
            BrushRef::Solid(color) => color.components[3],
            _ => 1.0,
        };
        if alpha == 0.0 {
            return;
        }
        if !self.signs.are_in(draw.font) {
            self.sink.glyph_run(draw, glyphs);
            return;
        }
        let em = f64::from(draw.font_size);
        // How large they are on the screen
        let [across, down, ..] = draw.transform.as_coeffs();
        let size = em * across.hypot(down);
        let sampler = ImageSampler {
            alpha,
            ..ImageSampler::default()
        };
        let mut others = Vec::new();
        for glyph in glyphs {
            match self.signs.sign(draw.font, glyph.id, size) {
                Sign::Outline => others.push(glyph),
                Sign::Broken => {}
                Sign::Picture { image, place } => {
                    let at = Affine::translate((f64::from(glyph.x), f64::from(glyph.y)));
                    let own = draw.glyph_transform.unwrap_or_default();
                    let place = draw.transform * at * own * Affine::scale(em) * *place;
                    let brush = ImageBrushRef { image, sampler };
                    let all = Size::new(image.width.into(), image.height.into()).to_rect();
                    Painter::new(&mut *self.sink)
                        .fill(all, brush)
                        .transform(place)
                        .composite(draw.composite)
                        .draw();
                }
            }
        }
        if !others.is_empty() {
            self.sink.glyph_run(draw, &mut others.into_iter());
        }
    }

    fn blurred_rounded_rect(&mut self, draw: BlurredRoundedRect) {
        self.sink.blurred_rounded_rect(draw);
    }
}
