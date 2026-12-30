//! The backend task: hands the shared backend's events to the app and its commands to it, and decodes pictures into Xilem
//! [`ImageBrush`] frames off the UI thread.

use std::path::{Path, PathBuf};

use tgrs_xilem_ui::atoms::picture::Logo;
use tokio::{sync::mpsc::UnboundedReceiver, task::JoinHandle};
#[cfg(feature = "media-preview")]
use xilem::{Blob, ImageFormat, peniko::ImageData};
use xilem::{ImageBrush, core::MessageProxy};

use crate::state::{BackendChannels, Outgoing, XEvent};

/// How often animations advance, and what goes away by itself is looked at.
const TICK: std::time::Duration = std::time::Duration::from_millis(120);

/// Passes commands and events between the app and the backend until the app goes away.
pub async fn run_backend(
    BackendChannels {
        mut requests,
        commands,
        events,
        shortcuts,
        themes,
    }: BackendChannels,
    proxy: MessageProxy<XEvent>,
) {
    let tick_proxy = proxy.clone();
    let tick_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(TICK);
        loop {
            interval.tick().await;
            if tick_proxy.message(XEvent::Tick).is_err() {
                break;
            }
        }
    });
    let told = [
        pass_on(events, &proxy, XEvent::Backend),
        pass_on(shortcuts, &proxy, XEvent::Shortcut),
        pass_on(themes, &proxy, XEvent::Theme),
    ];
    while let Some(out) = requests.recv().await {
        match out {
            Outgoing::Command(cmd) => {
                let _ = commands.send(cmd);
            }
            Outgoing::Decode(path) => decode_in_background(path, proxy.clone()),
            Outgoing::DecodePhoto(path) => decode_photo(path, proxy.clone()),
            Outgoing::DecodeBackground(path) => decode_whole(path, proxy.clone()),
            Outgoing::DecodeLogo(path) => decode_logo(path, proxy.clone()),
        }
    }
    for task in told {
        task.abort();
    }
    tick_task.abort();
}

/// Tells the app everything `from` brings, as `event`, until one of them is gone.
fn pass_on<T: Send + 'static>(
    mut from: UnboundedReceiver<T>,
    proxy: &MessageProxy<XEvent>,
    event: fn(T) -> XEvent,
) -> JoinHandle<()> {
    let proxy = proxy.clone();
    tokio::spawn(async move {
        while let Some(told) = from.recv().await {
            if proxy.message(event(told)).is_err() {
                break;
            }
        }
    })
}

#[cfg(feature = "media-preview")]
fn decode_in_background(path: PathBuf, proxy: MessageProxy<XEvent>) {
    tokio::task::spawn_blocking(move || {
        if let Some(frames) = decode_image_frames(&path) {
            let _ = proxy.message(XEvent::Decoded { path, frames });
        }
    });
}

#[cfg(not(feature = "media-preview"))]
fn decode_in_background(_path: PathBuf, _proxy: MessageProxy<XEvent>) {}

#[cfg(feature = "media-preview")]
fn decode_photo(path: PathBuf, proxy: MessageProxy<XEvent>) {
    /// As wide as it is shown at most, on a screen with two pixels for each logical one.
    const WIDTH: u32 = 208;

    tokio::task::spawn_blocking(move || {
        if let Ok(mut picture) = image::open(&path) {
            if picture.width().min(picture.height()) > WIDTH {
                picture = picture.resize_to_fill(WIDTH, WIDTH, image::imageops::Triangle);
            }
            let picture = rgba_to_brush(picture.to_rgba8());
            let _ = proxy.message(XEvent::Photo(path, picture));
        }
    });
}

#[cfg(not(feature = "media-preview"))]
fn decode_photo(_path: PathBuf, _proxy: MessageProxy<XEvent>) {}

#[cfg(feature = "media-preview")]
fn decode_whole(path: PathBuf, proxy: MessageProxy<XEvent>) {
    tokio::task::spawn_blocking(move || {
        if let Ok(picture) = image::open(&path) {
            let picture = rgba_to_brush(picture.to_rgba8());
            let _ = proxy.message(XEvent::Background(path, picture));
        }
    });
}

#[cfg(not(feature = "media-preview"))]
fn decode_whole(_path: PathBuf, _proxy: MessageProxy<XEvent>) {}

/// Decodes the theme's logo: an SVG, or with `media-preview` any picture.
fn decode_logo(path: PathBuf, proxy: MessageProxy<XEvent>) {
    tokio::task::spawn_blocking(move || {
        let drawing = std::fs::read_to_string(&path).ok();
        let drawing = drawing.and_then(|svg| Logo::drawing(&svg));
        if let Some(logo) = drawing.or_else(|| logo_pixels(&path)) {
            let _ = proxy.message(XEvent::Logo(path, logo));
        }
    });
}

#[cfg(feature = "media-preview")]
fn logo_pixels(path: &Path) -> Option<Logo> {
    /// As wide as it is shown at most, on a screen with two pixels for each logical one.
    const WIDTH: u32 = 208;

    let logo = image::open(path).ok()?.thumbnail(WIDTH, WIDTH);
    Some(Logo::Pixels(rgba_to_brush(logo.to_rgba8())))
}

#[cfg(not(feature = "media-preview"))]
fn logo_pixels(_path: &Path) -> Option<Logo> {
    None
}

/// A base64 JPEG minithumbnail as a brush.
#[cfg(feature = "media-preview")]
pub fn decode_minithumbnail(b64: &str) -> Option<ImageBrush> {
    let bytes = tgrs_app::session::view_model::decode_base64(b64)?;
    let img = image::load_from_memory(&bytes).ok()?;
    Some(rgba_to_brush(img.to_rgba8()))
}

/// Without `media-preview` nothing is decoded.
#[cfg(not(feature = "media-preview"))]
pub fn decode_minithumbnail(_b64: &str) -> Option<ImageBrush> {
    None
}

#[cfg(feature = "media-preview")]
fn rgba_to_brush(rgba: image::RgbaImage) -> ImageBrush {
    let (w, h) = rgba.dimensions();
    ImageBrush::new(ImageData {
        data: Blob::from(rgba.into_raw()),
        format: ImageFormat::Rgba8,
        alpha_type: xilem::peniko::ImageAlphaType::Alpha,
        width: w,
        height: h,
    })
}

#[cfg(feature = "media-preview")]
fn decode_image_frames(path: &Path) -> Option<Vec<ImageBrush>> {
    use image::AnimationDecoder;
    use std::{fs::File, io::BufReader};

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if ext == "gif"
        && let Ok(file) = File::open(path)
        && let Ok(decoder) = image::codecs::gif::GifDecoder::new(BufReader::new(file))
    {
        let mut frames = Vec::new();
        for frame in decoder.into_frames().take(24).flatten() {
            let dyn_img = image::DynamicImage::ImageRgba8(frame.into_buffer());
            frames.push(rgba_to_brush(dyn_img.thumbnail(200, 200).to_rgba8()));
        }
        if !frames.is_empty() {
            return Some(frames);
        }
    }
    if ext == "webp"
        && let Ok(file) = File::open(path)
        && let Ok(decoder) = image::codecs::webp::WebPDecoder::new(BufReader::new(file))
        && decoder.has_animation()
    {
        let mut frames = Vec::new();
        for frame in decoder.into_frames().take(24).flatten() {
            let dyn_img = image::DynamicImage::ImageRgba8(frame.into_buffer());
            frames.push(rgba_to_brush(dyn_img.thumbnail(200, 200).to_rgba8()));
        }
        if !frames.is_empty() {
            return Some(frames);
        }
    }

    let img = image::open(path).ok()?;
    let resized = img.thumbnail(320, 320);
    Some(vec![rgba_to_brush(resized.to_rgba8())])
}
