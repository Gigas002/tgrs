use ratatui::{Terminal, backend::TestBackend, style::Color};

use super::*;

/// Outside a terminal the picker draws in half blocks and takes a cell as 10×20 pixels.
#[test]
fn an_image_keeps_its_aspect_ratio_in_cells() {
    let area = Rect::new(0, 0, 40, 8);
    assert_eq!(fit(area, 80, 16), (40, 4), "wide: as wide as the area");
    assert_eq!(fit(area, 10, 160), (1, 8), "tall: as tall as the area");
    assert_eq!(fit(area, 0, 5), (40, 8), "no size: the whole area");
}

#[test]
fn an_image_is_drawn_where_its_alignment_says() {
    // 400×400 pixels in 10×4 cells of 10×20: 8 cells wide, 4 tall
    let white = image::RgbImage::from_pixel(400, 400, image::Rgb([255, 255, 255]));
    let mut image = Image::new(image::DynamicImage::ImageRgb8(white));
    let mut terminal = Terminal::new(TestBackend::new(10, 4)).unwrap();
    terminal
        .draw(|frame| image.draw(frame, frame.area(), Alignment::Right, true))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let drawn: Vec<u16> = (0..10)
        .filter(|&x| {
            let cell = &buffer[(x, 0)];
            cell.fg != Color::Reset || cell.bg != Color::Reset
        })
        .collect();
    assert_eq!(
        drawn,
        [2, 3, 4, 5, 6, 7, 8, 9],
        "8 cells wide, at the right"
    );
}

#[test]
fn images_fit_their_area() {
    let area = Rect::new(0, 0, 40, 8);
    let (width, height) = fit(area, 4000, 3000);
    assert!(width <= 40 && height <= 8);
    assert!(
        width == 40 || height == 8,
        "fills one side: {width}x{height}"
    );
}
