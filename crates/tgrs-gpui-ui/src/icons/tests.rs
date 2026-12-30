use super::*;

fn served(path: &str) -> Option<String> {
    let svg = Icons.load(path).unwrap()?;
    Some(String::from_utf8(svg.into_owned()).unwrap())
}

#[test]
fn an_icon_can_be_another_later_but_never_a_broken_one() {
    let good = |svg: &str| svg.starts_with("<svg");
    install_icons([("icons/a.svg", "<svg>1</svg>")], good);
    let before = drawn("icons/a.svg");
    assert_eq!(served(&before).unwrap(), "<svg>1</svg>");
    install_icons([("icons/a.svg", "<svg>1</svg>")], good);
    assert_eq!(drawn("icons/a.svg"), before);

    // GPUI would go on with what it drew for the path before
    install_icons([("icons/a.svg", "<svg>2</svg>")], good);
    let after = drawn("icons/a.svg");
    assert_ne!(after, before);
    assert_eq!(served(&after).unwrap(), "<svg>2</svg>");

    install_icons([("icons/a.svg", "a"), ("icons/b.svg", "b")], good);
    assert_eq!(drawn("icons/a.svg"), after);
    assert_eq!(served(&drawn("icons/b.svg")), None);
}

#[test]
fn a_component_gets_its_icon_by_name() {
    let icons = [
        ("icons/eye.svg", "<svg/>"),
        ("icons/eye_off.svg", "<svg />"),
    ];
    install_icons(icons, |_| true);
    assert_eq!(served("icons/eye.svg").unwrap(), "<svg/>");
    assert_eq!(served("icons/eye-off.svg").unwrap(), "<svg />");
    assert_eq!(served("icons/none.svg"), None);
}
