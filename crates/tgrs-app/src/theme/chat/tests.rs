use std::path::Path;

use crate::theme::{Theme, parse};

fn read(theme: &str) -> (Theme, Vec<String>) {
    parse(&theme.parse().unwrap(), Path::new(""), Path::new(""))
}

#[test]
fn a_compact_chat_has_smaller_gaps() {
    let (theme, warnings) = read(
        "[chat]\ncompact = true\navatars = false\nmedia_max_width = 200\n\
         bubble_tails = false\ngroup_window_secs = 120",
    );
    assert_eq!(warnings, [""; 0]);
    assert_eq!(theme.tokens.size("space.md"), 8.0);
    assert!(!theme.chat.avatars);
    assert_eq!(theme.chat.media_max_width, 200.0);
    assert!(!theme.chat.bubble_tails);
    assert_eq!(theme.chat.group_window_secs, 120);
}
