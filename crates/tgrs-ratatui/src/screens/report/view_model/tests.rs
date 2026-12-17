use tgrs_core::model::ReportOption;

use super::*;
use crate::ui::tests::create_test_app_context;

fn report(target: (i64, Vec<i64>), stage: Stage) -> Report {
    let mut report = Report::new(create_test_app_context());
    report.target = Some(target);
    report.stage = stage;
    report
}

#[test]
fn a_closed_report_shows_nothing() {
    assert!(build(&Report::new(create_test_app_context())).is_none());
}

#[test]
fn the_title_says_what_is_reported() {
    let title = |ids: Vec<i64>| match build(&report((5, ids), Stage::Sending)) {
        Some(ReportVm::Message { title, .. }) => title,
        other => panic!("{other:?}"),
    };
    // A chat the store doesn't know by name
    assert_eq!(title(vec![]), "Report chat");
    assert_eq!(title(vec![1]), "Report message");
    assert_eq!(title(vec![1, 2, 3]), "Report 3 messages");
}

#[test]
fn reasons_are_numbered_to_nine() {
    let options = (0..10)
        .map(|i| ReportOption {
            id: i.to_string(),
            text: format!("reason {i}"),
        })
        .collect();
    let stage = Stage::Choose {
        title: String::new(),
        options,
        selected: 0,
    };
    let Some(ReportVm::Choose(props)) = build(&report((5, vec![1]), stage)) else {
        panic!("not choosing");
    };
    assert_eq!(props.title, "Report message");
    assert_eq!(props.rows[8].key, "9");
    assert_eq!(props.rows[9].key, "");
}

#[test]
fn details_say_whether_they_are_needed() {
    let hint = |optional| match build(&report(
        (5, vec![1]),
        Stage::Write {
            option_id: "x".to_owned(),
            optional,
            input: TextInput::default(),
        },
    )) {
        Some(ReportVm::Write { hint, .. }) => hint,
        other => panic!("{other:?}"),
    };
    assert_eq!(hint(true), "optional; enter sends the report");
    assert_eq!(hint(false), "enter sends the report");
}
