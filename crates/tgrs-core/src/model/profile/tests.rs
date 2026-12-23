use super::*;

fn line(kind: ChatKind, status: &str) -> String {
    Profile {
        kind,
        status: status.to_owned(),
        ..Profile::default()
    }
    .status_line()
}

#[test]
fn a_count_says_what_it_counts() {
    assert_eq!(line(ChatKind::Group, "3"), "3 members");
    assert_eq!(line(ChatKind::Group, "1"), "1 member");
    assert_eq!(line(ChatKind::Channel, "1200"), "1200 subscribers");
    assert_eq!(line(ChatKind::Group, ""), "");
    assert_eq!(line(ChatKind::Private, "recently"), "recently");
}
