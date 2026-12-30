use xilem::masonry::parley::LayoutContext;

use super::*;

#[test]
fn other_fonts_replace_the_ones_before() {
    let names = |names: &[&'static str]| {
        let names = names.iter().map(|&n| FontFamilyName::Named(n.into()));
        let any = FontFamilyName::Generic(GenericFamily::SansSerif);
        FontFamily::List(names.chain([any]).collect())
    };
    install_fonts(&["One".into(), "Two".into()]);
    install_fonts(&["Three".into()]);
    assert_eq!(font_family(), names(&["Three"]));
    assert_eq!(own_family(Some("Own")), names(&["Own", "Three"]));
}

/// The start of a font file with `tables`.
fn font(tables: &[&[u8; 4]]) -> Vec<u8> {
    let mut file = vec![0, 1, 0, 0, 0, tables.len() as u8, 0, 0, 0, 0, 0, 0];
    for tag in tables {
        file.extend_from_slice(*tag);
        file.extend_from_slice(&[0; 12]);
    }
    file
}

#[test]
fn a_font_of_pictures_is_known() {
    assert!(only_pictures(&font(&[b"CBDT", b"cmap"])));
    assert!(only_pictures(&font(&[b"cmap", b"sbix"])));
    assert!(!only_pictures(&font(&[b"cmap", b"glyf"])));
    assert!(!only_pictures(&font(&[b"CBDT", b"COLR"])));
    let mut several = b"ttcf\0\x01\0\0\0\0\0\x01\0\0\0\x10".to_vec();
    several.extend(font(&[b"CBDT"]));
    assert!(only_pictures(&several));
    for broken in [
        &b""[..],
        b"ttcf",
        b"ttcf\0\x01\0\0\0\0\0\x01\xff\xff\xff\xff",
    ] {
        assert!(!only_pictures(broken));
    }
}

#[test]
fn every_character_of_a_password_is_the_same_dot() {
    let mut fonts = font_context(Vec::new(), &[]);
    let mut glyphs = |text: &str| {
        let mut context = LayoutContext::<()>::new();
        let mut layout = context.ranged_builder(&mut fonts, text, 1.0, true);
        layout.push_default(dots());
        let mut layout = layout.build(text);
        layout.break_all_lines(None);
        let runs = layout
            .lines()
            .flat_map(|line| line.runs().collect::<Vec<_>>());
        runs.flat_map(|run| run.clusters().collect::<Vec<_>>())
            .flat_map(|cluster| cluster.glyphs().collect::<Vec<_>>())
            .map(|glyph| (glyph.id, glyph.advance))
            .collect::<Vec<_>>()
    };
    let dot = glyphs("a")[0];
    assert_ne!((dot.0, dot.1), (0, 0.0));
    assert_eq!(glyphs("i W\u{e9}\u{43f}\u{65e5}\u{1f600}"), [dot; 7]);
}
