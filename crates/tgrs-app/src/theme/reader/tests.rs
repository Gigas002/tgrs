use super::*;

fn value(toml: &str) -> toml::Value {
    toml::from_str::<toml::Table>(&format!("v = {toml}")).unwrap()["v"].clone()
}

#[test]
fn hex_colors_have_six_or_eight_digits() {
    assert_eq!(hex("#0a0B0c"), Some(0x0a0b_0cff));
    assert_eq!(hex("#0a0b0c80"), Some(0x0a0b_0c80));
    for wrong in [
        "", "#", "0a0b0c", "#abc", "#0a0b0", "#+a0b0c", "#gg0000", "#ééé",
    ] {
        assert_eq!(hex(wrong), None, "{wrong}");
    }
}

#[test]
fn a_color_can_be_a_name() {
    let mut reader = Reader::default();
    reader.read_palette(&toml::from_str("blue = '#0000ff'\nbad = 'blue'").unwrap());
    assert_eq!(reader.warnings.len(), 1);
    assert_eq!(reader.color("c", &value("'blue'"), None), Some(0x0000_ffff));
    let tokens = Tokens::new(14.0, false);
    let window = value("'surface.window'");
    assert_eq!(reader.color("c", &window, Some(&tokens)), Some(0x1721_2bff));
    assert_eq!(reader.color("c", &window, None), None);
    assert!(reader.warnings[1].starts_with("c must be"));
}

#[test]
fn a_number_has_limits() {
    let mut reader = Reader::default();
    assert_eq!(reader.number("n", &value("3"), 0.0, 10.0), Some(3.0));
    assert_eq!(reader.number("n", &value("2.5"), 0.0, 10.0), Some(2.5));
    for wrong in ["-1", "11", "nan", "inf", "'3'"] {
        assert_eq!(
            reader.number("n", &value(wrong), 0.0, 10.0),
            None,
            "{wrong}"
        );
    }
    assert_eq!(reader.warnings.len(), 5);
}
