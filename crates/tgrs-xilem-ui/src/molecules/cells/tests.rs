use super::*;
use crate::{
    icons::Icons,
    tokens::{Controls, Face, Faces, Form, Palette, Spacing, Style, Typography},
};

fn theme() -> Theme {
    Theme {
        palette: Palette::new(|_| 0xff, &[1]),
        spacing: Spacing::new(|_| 8.0),
        typography: Typography::new(|_| 14.0),
        faces: Faces::new(|_| Face::new(None, 14.0, false)),
        controls: Controls::new(|_| Style::default()),
        form: Form::default(),
        icons: Icons {
            back: "",
            close: "",
            link: "",
            pin: "",
            more: "",
            check: "",
            check_double: "",
            star: "",
            circle: "",
        },
        show_avatars: true,
        bubble_tails: true,
    }
}

#[test]
fn a_shaken_cell_goes_from_side_to_side_and_back() {
    let at = |sixths: f64| aside(sixths / 6.0);
    assert_eq!([at(0.0), at(6.0)], [0.0, 0.0]);
    for (sixths, place) in [(1.0, 4.0), (2.0, -4.0), (1.5, 0.0), (5.5, 2.0)] {
        let is = at(sixths);
        assert!((is - place).abs() < 1e-9, "{sixths}: {is}");
    }
    // An animation can go too far
    assert_eq!([aside(-0.1), aside(1.1)], [0.0, 0.0]);
}

#[test]
fn only_what_is_new_moves() {
    let cells = |digits: &str, shaken| Cells {
        cells: (0..3)
            .map(|at| Cell {
                digit: digits.chars().nth(at),
                shaken: if at == 1 { shaken } else { 0 },
            })
            .collect(),
        active: 0,
        wrong: false,
        name: "Code".into(),
        focus: 0,
    };
    let mut widget = CellsWidget::new(cells("1", 1), theme());
    assert_eq!(widget.moving, [Moving::OVER; 3]);
    assert!(widget.change(cells("12", 1)));
    let comes = Moving {
        digit: 0.0,
        ..Moving::OVER
    };
    assert_eq!(widget.moving, [Moving::OVER, comes, Moving::OVER]);
    widget.moving[1] = Moving::OVER;
    // One that goes only goes
    assert!(!widget.change(cells("1", 1)));
    assert!(widget.change(cells("1", 2)));
    assert_eq!(widget.moving[1].shake, 0.0);
}
