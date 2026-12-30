use gpui::{KeyContext, Keymap, Keystroke};
use tgrs_gpui_ui::molecules::menu::{Key, MENU};

use super::{RunShortcut, app_keys};

/// What `chord` does while the focus is in `context`.
fn action(chord: &'static str, context: &str) -> Box<dyn gpui::Action> {
    let keymap = Keymap::new(app_keys().collect());
    let chord = Keystroke::parse(chord).unwrap();
    let context = KeyContext::parse(context).unwrap();
    let (found, _) = keymap.bindings_for_input(&[chord], &[context]);
    found.first().unwrap().action().boxed_clone()
}

#[test]
fn escape_is_for_the_menu_that_is_open() {
    let done = action("escape", MENU);
    assert_eq!(done.as_any().downcast_ref::<Key>(), Some(&Key::Close));
    let elsewhere = action("escape", "Chat");
    assert!(elsewhere.as_any().is::<RunShortcut>());
}
