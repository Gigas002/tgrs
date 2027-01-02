use super::*;

/// A font file with nothing but these groups of characters, in a table for each list.
fn font(maps: &[&[[u32; 2]]]) -> Vec<u8> {
    let mut map = vec![0, 0, 0, maps.len() as u8];
    let mut parts: Vec<u8> = Vec::new();
    for groups in maps {
        let start = 4 + maps.len() * 8 + parts.len();
        map.extend([0, 3, 0, 10]);
        map.extend((start as u32).to_be_bytes());
        parts.extend([0, 12, 0, 0]);
        parts.extend((16 + groups.len() as u32 * 12).to_be_bytes());
        parts.extend([0; 4]);
        parts.extend((groups.len() as u32).to_be_bytes());
        for ([first, last], sign) in groups.iter().zip(1_u32..) {
            for number in [*first, *last, sign * 10] {
                parts.extend(number.to_be_bytes());
            }
        }
    }
    map.extend(parts);
    let mut file = vec![0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0];
    for (tag, start) in [(b"CBDT", 0), (b"cmap", 44_u32)] {
        file.extend(tag);
        file.extend([0; 4]);
        file.extend(start.to_be_bytes());
        file.extend((map.len() as u32).to_be_bytes());
    }
    file.extend(map);
    file
}

const LETTERS: [u32; 2] = [LETTER; 2];

#[test]
fn a_font_of_emoji_gets_the_letter_gpui_looks_for() {
    let digits = [0x30, 0x39];
    let emoji = [0x1F600, 0x1F64F];
    let file = font(&[&[digits, [0xA9, 0xA9], [0xAE, 0xAE], emoji]]);
    let copy = with_letter(&file).unwrap();
    assert_eq!(copy, font(&[&[digits, LETTERS, [0xAE, 0xAE], emoji]]));
    // Now it has one
    assert_eq!(with_letter(&copy), None);
}

#[test]
fn every_table_of_characters_gets_it() {
    let map = [[0x20, 0x20], [0xA9, 0xA9]];
    let changed = [[0x20, 0x20], LETTERS];
    let copy = with_letter(&font(&[&map, &map]));
    assert_eq!(copy, Some(font(&[&changed, &changed])));
}

#[test]
fn a_font_that_needs_nothing_or_can_not_be_changed_stays() {
    let letters = [[0x20, 0x7E], [0xA9, 0xA9]];
    assert_eq!(with_letter(&font(&[&letters])), None);
    // The first after the letter are several
    assert_eq!(with_letter(&font(&[&[[0x20, 0x39], [0xA9, 0xAE]]])), None);
    assert_eq!(with_letter(&font(&[&[[0x20, 0x39]]])), None);
    assert_eq!(with_letter(&font(&[])), None);
}

#[test]
fn a_broken_file_is_left_alone() {
    let file = font(&[&[[0x30, 0x39], [0xA9, 0xA9]]]);
    for end in 0..file.len() - 4 {
        assert_eq!(with_letter(&file[..end]), None, "{end}");
    }
}
