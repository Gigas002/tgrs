use super::*;

#[test]
fn it_names_the_version_and_says_loading_until_the_name_comes() {
    assert_eq!(
        build("1.2.3", None),
        TitleBarVm {
            title: "tgrs - v1.2.3".to_owned(),
            status: Status::Loading("Loading...".to_owned()),
        }
    );
}

#[test]
fn it_names_who_is_signed_in() {
    assert_eq!(
        build("1.2.3", Some("Ferris")).status,
        Status::Connected {
            label: "Connected as".to_owned(),
            name: "Ferris".to_owned(),
        }
    );
}
