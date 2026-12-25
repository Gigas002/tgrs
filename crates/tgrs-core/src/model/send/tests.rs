use super::{SendAs, album_groups, is_photo, send_groups};

#[test]
fn photos_are_told_by_their_extension() {
    assert!(is_photo("pic.jpg"));
    assert!(is_photo("pic.JPEG"));
    assert!(is_photo("pic.png"));
    assert!(is_photo("pic.webp"));
    assert!(!is_photo("anim.gif"));
    assert!(!is_photo("doc.pdf"));
    assert!(!is_photo("noext"));
}

#[test]
fn albums_split_evenly() {
    let eleven: Vec<String> = (1..=11).map(|i| format!("{i}.jpg")).collect();
    let groups = album_groups(&eleven);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].len(), 6);
    assert_eq!(groups[1].len(), 5);
}

#[test]
fn photos_and_files_stay_in_separate_albums() {
    let paths = vec!["a.jpg".to_owned(), "b.pdf".to_owned(), "c.png".to_owned()];
    assert_eq!(
        send_groups(&paths, SendAs::Photos),
        vec![vec!["a.jpg", "c.png"], vec!["b.pdf"]]
    );
    assert_eq!(
        send_groups(&paths, SendAs::Files),
        vec![vec!["a.jpg", "b.pdf", "c.png"]]
    );
}
