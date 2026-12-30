use super::*;

#[test]
fn parses_comments_hex_formats_and_alias_chains() {
    let src = r"
        // Night theme snippet
        windowBg: #17212B;
        /* block comment
           spanning two lines */
        dialogsBg: windowBg;
        menuBg: dialogsBg;
        shortHex: #AbC;
        withAlpha: #213040D5;
    ";
    let p = parse_palette(src).unwrap();
    assert_eq!(
        p.colors.get("windowBg").map(String::as_str),
        Some("#17212b")
    );
    assert_eq!(
        p.colors.get("dialogsBg").map(String::as_str),
        Some("#17212b")
    );
    assert_eq!(p.colors.get("menuBg").map(String::as_str), Some("#17212b"));
    assert_eq!(
        p.colors.get("shortHex").map(String::as_str),
        Some("#aabbcc")
    );
    assert_eq!(
        p.colors.get("withAlpha").map(String::as_str),
        Some("#213040d5")
    );

    let round_trip = parse_palette(&serialize_palette(&p)).unwrap();
    assert_eq!(round_trip, p);
}

#[test]
fn detects_alias_cycles_and_unknown_aliases() {
    let err = parse_palette("a: b;\nb: a;\n").unwrap_err();
    assert!(matches!(err, ThemeError::AliasCycle { .. }));

    let err = parse_palette("windowBg: missingToken;\n").unwrap_err();
    assert!(matches!(err, ThemeError::UnknownAlias { name } if name == "missingToken"));

    let err = parse_palette("windowBg: #12345;\n").unwrap_err();
    assert!(matches!(err, ThemeError::PaletteSyntax { line: 1, .. }));
}

#[test]
fn strips_utf8_bom_and_rejects_empty_palette() {
    let p = parse_palette("\u{feff}windowBg: #17212b;\n").unwrap();
    assert_eq!(
        p.colors.get("windowBg").map(String::as_str),
        Some("#17212b")
    );

    assert!(matches!(
        parse_palette("   // only comments\n/* nothing here */\n"),
        Err(ThemeError::PaletteSyntax { line: 1, .. })
    ));
}

#[test]
fn resolves_deep_alias_chain_iteratively_without_stack_overflow() {
    let depth = 5_000;
    let mut src = String::from("c0: #112233;\n");
    for i in 1..=depth {
        use std::fmt::Write;
        let _ = writeln!(src, "c{i}: c{};", i - 1);
    }
    let p = parse_palette(&src).unwrap();
    assert_eq!(
        p.colors.get(&format!("c{depth}")).map(String::as_str),
        Some("#112233")
    );
}
