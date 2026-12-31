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
