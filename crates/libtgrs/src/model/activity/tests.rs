use crate::model::activity::*;
use tdlib_rs::enums::ChatAction;
use tdlib_rs::types::ChatActionUploadingDocument;

#[test]
fn actions_are_told_apart() {
    assert_eq!(ActivityKind::of(&ChatAction::Cancel), None);
    assert_eq!(
        ActivityKind::of(&ChatAction::UploadingDocument(
            ChatActionUploadingDocument { progress: 10 }
        )),
        Some(ActivityKind::SendingFile)
    );
    assert_eq!(
        ActivityKind::of(&ChatAction::ChoosingSticker),
        Some(ActivityKind::ChoosingSticker)
    );
}

#[test]
fn text_names_people_in_groups_only() {
    let typing = |name: &str| (name.to_owned(), ActivityKind::Typing);
    assert_eq!(activity_text(&[], true), None);
    assert_eq!(
        activity_text(&[typing("Ferris")], false).as_deref(),
        Some("typing…")
    );
    assert_eq!(
        activity_text(&[("Ada".into(), ActivityKind::SendingFile)], true).as_deref(),
        Some("Ada is sending a file…")
    );
    assert_eq!(
        activity_text(
            &[typing("Ada"), ("Bo".into(), ActivityKind::ChoosingSticker)],
            true
        )
        .as_deref(),
        Some("Ada and Bo are busy…")
    );
    assert_eq!(
        activity_text(&[typing("Ada"), typing("Bo"), typing("Cy")], true).as_deref(),
        Some("Ada and 2 others are busy…")
    );
}
