use tgrs_app::session::{
    Action,
    view_model::menu::{MenuItem, MenuVm},
};
use tgrs_gpui_ui::molecules::menu::Walk;

use super::reached;

fn item(label: &str, submenu: Vec<MenuItem>) -> MenuItem {
    MenuItem {
        icon: None,
        label: label.into(),
        danger: false,
        armed: false,
        divided: false,
        action: Action::CloseMenu,
        submenu,
    }
}

#[test]
fn the_reached_entry_may_be_in_the_menu_beside() {
    let beside = vec![item("an hour", Vec::new()), item("forever", Vec::new())];
    let vm = MenuVm {
        reactions: Vec::new(),
        more_reactions: None,
        items: vec![item("view", Vec::new()), item("mute", beside)],
    };
    let label = |entry, beside: Option<usize>| {
        let walk = Walk {
            entry,
            open: beside.is_some(),
            beside,
        };
        reached(&vm, walk).map(|item| item.label.as_str())
    };
    assert_eq!(label(None, None), None);
    assert_eq!(label(Some(1), None), Some("mute"));
    assert_eq!(label(Some(1), Some(1)), Some("forever"));
    assert_eq!(label(Some(1), Some(2)), None);
}
