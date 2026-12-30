//! Links as QR codes, for every screen that shows one and every way to draw it: signing in,
//! profiles, the terminal.

use std::sync::Arc;

use qrcode::{Color, EcLevel, QrCode, render::unicode::Dense1x2};

/// Empty modules around the code: scanners need them to find it.
pub const QUIET_ZONE: usize = 4;

/// How a code is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// A picture may cover the middle: the code has more modules to spare.
    pub marked: bool,
    /// The modules' color, `0xRRGGBBAA`, on white.
    pub color: u32,
    /// The pictures have the [`QUIET_ZONE`]; without it, whoever draws them leaves space.
    pub quiet_zone: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            marked: false,
            color: 0x0E16_21FF,
            quiet_zone: true,
        }
    }
}

impl Style {
    /// Red, green and blue of a module on white.
    fn rgb(self) -> [u8; 3] {
        let [r, g, b, a] = self.color.to_be_bytes().map(u32::from);
        // At most 255 again
        [r, g, b].map(|part| ((part * a + 255 * (255 - a)) / 255) as u8)
    }

    /// Empty modules on each side of the pictures.
    fn quiet(self) -> usize {
        if self.quiet_zone { QUIET_ZONE } else { 0 }
    }
}

/// A link as a QR code. Cloning is cheap.
#[derive(Clone, PartialEq, Eq)]
pub struct Qr {
    link: Arc<str>,
    style: Style,
    width: usize,
    bmp: Arc<[u8]>,
    code: Arc<[bool]>,
}

/// The link may sign somebody in, so it isn't shown.
impl std::fmt::Debug for Qr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Qr")
            .field("link", &"<redacted>")
            .field("width", &self.width)
            .field("style", &self.style)
            .finish()
    }
}

impl Qr {
    /// `link` as a QR code; `None` when the link is too long.
    pub fn new(link: &str, style: Style) -> Option<Self> {
        let level = if style.marked { EcLevel::Q } else { EcLevel::M };
        let code = QrCode::with_error_correction_level(link, level).ok()?;
        let width = code.width();
        let code: Arc<[bool]> = code
            .into_colors()
            .into_iter()
            .map(|color| color == Color::Dark)
            .collect();
        Some(Self {
            link: link.into(),
            style,
            width,
            bmp: bmp(width, &code, style).into(),
            code,
        })
    }

    /// Whether it is the code of `link`, made like this.
    pub fn is_of(&self, link: &str, style: Style) -> bool {
        &*self.link == link && self.style == style
    }

    /// What it links to.
    pub fn link(&self) -> &str {
        &self.link
    }

    /// Modules on a side, without the quiet zone.
    pub fn width(&self) -> usize {
        self.width
    }

    /// A bitmap of 8 pixels per module.
    pub fn bmp(&self) -> &Arc<[u8]> {
        &self.bmp
    }

    /// An SVG of 1 unit per module.
    pub fn svg(&self) -> String {
        use std::fmt::Write as _;

        let quiet = self.style.quiet();
        let total = self.width + quiet * 2;
        let [r, g, b] = self.style.rgb();
        let mut path = String::with_capacity(self.code.len() * 8);
        let dark = self.code.iter().enumerate().filter(|(_, dark)| **dark);
        for (x, y) in dark.map(|(at, _)| (at % self.width, at / self.width)) {
            let _ = write!(path, "M{} {}h1v1h-1z", x + quiet, y + quiet);
        }
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {total} {total}" shape-rendering="crispEdges"><rect width="{total}" height="{total}" fill="#FFFFFF"/><path d="{path}" fill="#{r:02X}{g:02X}{b:02X}"/></svg>"##
        )
    }

    /// Lines of half-height blocks with the quiet zone, for a terminal.
    pub fn lines(&self) -> Vec<String> {
        let colors: Vec<Color> = self
            .code
            .iter()
            .map(|dark| if *dark { Color::Dark } else { Color::Light })
            .collect();
        qrcode::render::Renderer::<Dense1x2>::new(&colors, self.width, QUIET_ZONE as u32)
            .build()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// The bitmap of a code: one bit per pixel, so that a row of a module is a byte. It needs
/// no library, and every toolkit reads it.
fn bmp(width: usize, code: &[bool], style: Style) -> Vec<u8> {
    /// Pixels on a side of a module: sharp on dense screens too.
    const SCALE: usize = 8;
    /// The headers of the file and of the picture, and its two colors.
    const HEAD: usize = 14 + 40 + 8;

    let quiet = style.quiet();
    let total = width + quiet * 2;
    let row = total.next_multiple_of(4);
    let side = (total * SCALE) as u32;
    let size = (HEAD + row * total * SCALE) as u32;
    let mut bytes = Vec::with_capacity(size as usize);
    bytes.extend(b"BM");
    for number in [size, 0, HEAD as u32, 40, side, side] {
        bytes.extend(number.to_le_bytes());
    }
    // One plane of one bit
    bytes.extend([1, 0, 1, 0]);
    for number in [0, 0, 0, 0, 2, 0] {
        bytes.extend(u32::to_le_bytes(number));
    }
    // The modules' color and white, blue first
    let [r, g, b] = style.rgb();
    bytes.extend([b, g, r, 0, 0xFF, 0xFF, 0xFF, 0]);
    // The lowest row is the first
    for y in (0..total).rev() {
        let mut modules = vec![0xFF; row];
        if let Some(line) = (y.checked_sub(quiet)).and_then(|y| code.chunks(width).nth(y)) {
            for (module, dark) in modules[quiet..].iter_mut().zip(line) {
                if *dark {
                    *module = 0;
                }
            }
        }
        for _ in 0..SCALE {
            bytes.extend(&modules);
        }
    }
    bytes
}

#[cfg(test)]
mod tests;
