//! Links as QR codes, for every screen that shows one and every way to draw it: signing in,
//! profiles, the terminal.

use std::sync::Arc;

use qrcode::{Color, EcLevel, QrCode, render::unicode::Dense1x2};

/// Empty modules around the code: scanners need them to find it.
pub const QUIET_ZONE: usize = 4;

/// A link as a QR code. Cloning is cheap.
#[derive(Clone, PartialEq, Eq)]
pub struct Qr {
    link: Arc<str>,
    marked: bool,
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
            .field("marked", &self.marked)
            .finish()
    }
}

impl Qr {
    /// `link` as a QR code. When it is `marked`, a picture may cover its middle: it has more
    /// modules to spare. `None` when the link is too long.
    pub fn new(link: &str, marked: bool) -> Option<Self> {
        let level = if marked { EcLevel::Q } else { EcLevel::M };
        let code = QrCode::with_error_correction_level(link, level).ok()?;
        let width = code.width();
        let code: Arc<[bool]> = code
            .into_colors()
            .into_iter()
            .map(|color| color == Color::Dark)
            .collect();
        Some(Self {
            link: link.into(),
            marked,
            width,
            bmp: bmp(width, &code).into(),
            code,
        })
    }

    /// Whether it is the code of `link`, with or without space for a mark.
    pub fn is_of(&self, link: &str, marked: bool) -> bool {
        &*self.link == link && self.marked == marked
    }

    /// What it links to.
    pub fn link(&self) -> &str {
        &self.link
    }

    /// Whether a picture may cover its middle.
    pub fn marked(&self) -> bool {
        self.marked
    }

    /// Modules on a side, without the quiet zone.
    pub fn width(&self) -> usize {
        self.width
    }

    /// A bitmap of 8 pixels per module with the quiet zone.
    pub fn bmp(&self) -> &Arc<[u8]> {
        &self.bmp
    }

    /// An SVG of 1 unit per module with the quiet zone.
    pub fn svg(&self) -> String {
        use std::fmt::Write as _;

        let total = self.width + QUIET_ZONE * 2;
        let mut path = String::with_capacity(self.code.len() * 8);
        let dark = self.code.iter().enumerate().filter(|(_, dark)| **dark);
        for (x, y) in dark.map(|(at, _)| (at % self.width, at / self.width)) {
            let _ = write!(path, "M{} {}h1v1h-1z", x + QUIET_ZONE, y + QUIET_ZONE);
        }
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {total} {total}" shape-rendering="crispEdges"><rect width="{total}" height="{total}" fill="#FFFFFF"/><path d="{path}" fill="#0E1621"/></svg>"##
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
fn bmp(width: usize, code: &[bool]) -> Vec<u8> {
    /// Pixels on a side of a module: sharp on dense screens too.
    const SCALE: usize = 8;
    /// The headers of the file and of the picture, and its two colors.
    const HEAD: usize = 14 + 40 + 8;

    let total = width + QUIET_ZONE * 2;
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
    // #0E1621 and white, blue first
    bytes.extend([0x21, 0x16, 0x0E, 0, 0xFF, 0xFF, 0xFF, 0]);
    // The lowest row is the first
    for y in (0..total).rev() {
        let mut modules = vec![0xFF; row];
        if let Some(line) = (y.checked_sub(QUIET_ZONE)).and_then(|y| code.chunks(width).nth(y)) {
            for (module, dark) in modules[QUIET_ZONE..].iter_mut().zip(line) {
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
