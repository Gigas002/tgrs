use super::super::tests::popup;
use super::*;
use crate::ui::tests::popup_text;
use crate::{app::action::Action, ui::component_traits::Component};

#[test]
fn a_closed_popup_shows_nothing() {
    let (mut popup, _rx) = popup();
    popup.update(Action::HideDownloads);
    assert!(build(&popup).is_none());
}

#[test]
fn downloads_show_their_state_and_finished_ones_dim() {
    let (mut popup, _rx) = popup();
    popup.refresh();
    let vm = build(&popup).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Downloads · p pause/resume · x cancel · enter open · c clear".to_owned(),
            vec![
                "> ✓ c.mp3 · 1.0 KiB · done".to_owned(),
                "  ⏸ b.pdf · 0 B / 1.0 KiB · 0% · paused".to_owned(),
                "  ⬇ a.zip · 0 B / 1.0 KiB · 0% · downloading".to_owned(),
            ]
        )
    );
}
