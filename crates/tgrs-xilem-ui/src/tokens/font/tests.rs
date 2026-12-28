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
