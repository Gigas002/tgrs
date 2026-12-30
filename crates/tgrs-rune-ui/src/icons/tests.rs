use super::*;

const DOT: &str = r#"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M4 4h9v9z"/></svg>"#;

fn has(path: &str) -> Option<String> {
    ICONS.with_borrow(|icons| icons.get(path).map(|(svg, _)| svg.clone()))
}

#[test]
fn an_icon_can_be_another_later_but_never_a_broken_one() {
    install_icons([("icons/a.svg", DOT)]);
    let line = DOT.replace("9z", "9");
    install_icons([("icons/a.svg", line.as_str())]);
    assert_eq!(has("icons/a.svg").unwrap(), line);
    for broken in ["", "<svg", "<svg><script>1</script></svg>"] {
        install_icons([("icons/a.svg", broken), ("icons/b.svg", broken)]);
    }
    assert_eq!(has("icons/a.svg").unwrap(), line);
    assert_eq!(has("icons/b.svg"), None);
}
