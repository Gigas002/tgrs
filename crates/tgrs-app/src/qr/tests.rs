use super::{QUIET_ZONE, Qr};

/// As long as the links Telegram gives to sign in.
const LOGIN: &str = "tg://login?token=AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA";

#[test]
fn a_marked_code_has_modules_to_spare() {
    let plain = Qr::new(LOGIN, false).unwrap();
    let marked = Qr::new(LOGIN, true).unwrap();
    assert!(plain.width() < marked.width());
    // What Telegram Desktop shows for the same link
    assert_eq!(marked.width(), 41);
    assert!(marked.is_of(LOGIN, true) && !marked.is_of(LOGIN, false));
    assert!(!marked.is_of("tg://login?token=other", true));
}

#[test]
fn every_way_to_draw_it_shows_the_same_modules() {
    let qr = Qr::new("https://t.me/alice", false).unwrap();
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
fn a_link_that_is_too_long_has_no_code() {
    assert_eq!(Qr::new(&"a".repeat(3000), false), None);
}

#[test]
fn the_link_isnt_in_the_logs() {
    let qr = Qr::new(LOGIN, true).unwrap();
    assert!(!format!("{qr:?}").contains("AQID"));
}
