use super::{QUIET_ZONE, Qr, Style};

/// As long as the links Telegram gives to sign in.
const LOGIN: &str = "tg://login?token=AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA";

const PLAIN: Style = Style {
    marked: false,
    color: 0x0E16_21FF,
    quiet_zone: true,
};
const MARKED: Style = Style {
    marked: true,
    ..PLAIN
};

#[test]
fn a_marked_code_has_modules_to_spare() {
    let plain = Qr::new(LOGIN, PLAIN).unwrap();
    let marked = Qr::new(LOGIN, MARKED).unwrap();
    assert!(plain.width() < marked.width());
    // What Telegram Desktop shows for the same link
    assert_eq!(marked.width(), 41);
    assert!(marked.is_of(LOGIN, MARKED) && !marked.is_of(LOGIN, PLAIN));
    assert!(!marked.is_of("tg://login?token=other", MARKED));
}

#[test]
fn every_way_to_draw_it_shows_the_same_modules() {
    let qr = Qr::new("https://t.me/alice", PLAIN).unwrap();
    let total = qr.width() + QUIET_ZONE * 2;

    let lines = qr.lines();
    let mut drawn = Vec::new();
    for (row, line) in lines.iter().enumerate() {
        assert_eq!(line.chars().count(), total);
        for (x, block) in line.chars().enumerate() {
            let (upper, lower) = match block {
                '█' => (true, true),
                '▀' => (true, false),
                '▄' => (false, true),
                _ => (false, false),
            };
            drawn.extend(upper.then_some((x, row * 2)));
            drawn.extend(lower.then_some((x, row * 2 + 1)));
        }
    }
    assert_eq!(lines.len(), total.div_ceil(2));

    let svg = qr.svg();
    assert_eq!(svg.matches("h1v1h-1z").count(), drawn.len());
    for (x, y) in &drawn {
        assert!(svg.contains(&format!("M{x} {y}h1v1h-1z")), "{x} {y}");
    }

    // One bit per pixel, 8 pixels per module, the lowest row first
    let bmp = qr.bmp();
    let number = |at: usize| u32::from_le_bytes(bmp[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!((&bmp[..2], number(2)), (&b"BM"[..], bmp.len()));
    assert_eq!((number(18), number(22)), (total * 8, total * 8));
    let row = (bmp.len() - number(10)) / (total * 8);
    for y in 0..total {
        for x in 0..total {
            let module = bmp[number(10) + (total * 8 - 1 - y * 8) * row + x];
            assert_eq!(module == 0, drawn.contains(&(x, y)), "{x} {y}");
        }
    }
}

#[test]
fn a_code_has_the_color_and_the_space_of_its_style() {
    let bare = Style {
        color: 0xFF00_0080,
        quiet_zone: false,
        ..PLAIN
    };
    let qr = Qr::new("https://t.me/alice", bare).unwrap();
    let bmp = qr.bmp();
    assert_eq!(bmp[18..22], (qr.width() as u32 * 8).to_le_bytes());
    // Half of red on white, blue first
    assert_eq!(bmp[54..58], [0x7F, 0x7F, 0xFF, 0]);
    let svg = qr.svg();
    assert!(svg.contains(&format!("viewBox=\"0 0 {0} {0}\"", qr.width())));
    assert!(svg.contains("M0 0h1v1h-1z") && svg.contains("#FF7F7F"));
    // A terminal has no plate around it
    assert_eq!(qr.lines().len(), (qr.width() + 2 * QUIET_ZONE).div_ceil(2));
}

#[test]
fn a_link_that_is_too_long_has_no_code() {
    assert_eq!(Qr::new(&"a".repeat(3000), PLAIN), None);
}

#[test]
fn the_link_isnt_in_the_logs() {
    let qr = Qr::new(LOGIN, MARKED).unwrap();
    assert!(!format!("{qr:?}").contains("AQID"));
}
