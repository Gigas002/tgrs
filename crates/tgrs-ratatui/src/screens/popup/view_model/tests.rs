use super::*;

fn entry(label: &str) -> Entry {
    Entry {
        label: label.to_owned(),
        action: Some(Action::Quit),
        ..Entry::default()
    }
}

fn popup(entries: Vec<Entry>) -> PopupVm {
    PopupVm {
        entries,
        ..PopupVm::default()
    }
}

#[test]
fn the_highlight_starts_on_what_can_be_picked() {
    let told = Entry::default();
    let bulk = || Entry {
        bulk: true,
        ..entry("all")
    };
    assert_eq!(popup(Vec::new()).first(), 0);
    assert_eq!(popup(vec![bulk(), told.clone(), entry("a")]).first(), 2);
    // Only what is done to all of it
    assert_eq!(popup(vec![told.clone(), bulk()]).first(), 1);
    // What waits for a confirmation comes before the rest
    let armed = Entry {
        armed: true,
        ..entry("leave")
    };
    assert_eq!(popup(vec![entry("a"), armed]).first(), 1);
}

#[test]
fn moving_stops_at_the_ends() {
    let vm = popup(vec![entry("a"), entry("b")]);
    assert_eq!(vm.step(0, false), 0);
    assert_eq!(vm.step(0, true), 1);
    assert_eq!(vm.step(1, true), 1);
    assert_eq!(popup(Vec::new()).step(0, true), 0);
}

#[test]
fn tabs_go_around() {
    let tab = |active, action| DrawerTab {
        label: String::new(),
        active,
        action,
    };
    let vm = PopupVm {
        tabs: vec![
            tab(false, SessionAction::CloseMenu),
            tab(true, SessionAction::CloseOverlay),
        ],
        ..PopupVm::default()
    };
    assert_eq!(vm.stepped_tab(true), Some(SessionAction::CloseMenu));
    assert_eq!(vm.stepped_tab(false), Some(SessionAction::CloseMenu));
    assert_eq!(PopupVm::default().stepped_tab(true), None);
}

#[test]
fn the_shortest_key_is_shown() {
    let keys = ["ctrl+c", "y"].map(|key| key.parse().unwrap());
    let sorted = shortest_first(keys.to_vec());
    assert_eq!(sorted[0].to_string(), "y");
}
