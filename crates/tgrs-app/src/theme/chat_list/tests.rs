use std::path::Path;

use super::*;
use crate::theme::{Theme, parse};

fn read(theme: &str) -> (Theme, Vec<String>) {
    parse(&theme.parse().unwrap(), Path::new(""), Path::new(""))
}

#[test]
fn a_theme_says_what_the_rows_tell() {
    assert_eq!(read("").0.chat_list, ChatList::default());
    let file = "[chat_list]\nkinds = true\nauthors = true\nmedia = 'colored'\nsnippet = 90\n\
                archive = 'row'";
    let (theme, warnings) = read(file);
    assert_eq!(warnings, [""; 0]);
    let told = ChatList {
        kinds: true,
        authors: true,
        media: Media::Colored,
        snippet: 90,
        archive: Archive::Row,
    };
    assert_eq!(theme.chat_list, told);
}

#[test]
fn a_wrong_entry_keeps_the_default() {
    let (theme, warnings) = read("[chat_list]\nkinds = 1\nsnippet = 3\nmedia = 'big'\nrows = 2");
    assert_eq!(theme.chat_list, ChatList::default());
    assert_eq!(warnings.len(), 4, "{warnings:?}");
}
