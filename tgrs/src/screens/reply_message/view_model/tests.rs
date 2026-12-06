use super::*;

#[test]
fn it_quotes_the_message() {
    assert_eq!(
        build("hello"),
        ReplyMessageVm {
            title: "Replying to".to_owned(),
            text: "hello".to_owned(),
        }
    );
}
