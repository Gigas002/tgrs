use super::*;

#[test]
fn a_file_is_requested_once() {
    let mut m = MediaState::default();
    assert!(m.request(1));
    assert!(!m.request(1));
    m.ready(2, PathBuf::from("/a"));
    assert!(!m.request(2));
    assert_eq!(m.path(2), Some(&PathBuf::from("/a")));
}

#[test]
fn eviction_keeps_only_the_kept_files_past_the_limit() {
    let mut m = MediaState::default();
    for id in 0..4 {
        m.ready(id, PathBuf::from(format!("/{id}")));
    }
    let keep = HashSet::from([1]);
    assert!(!m.evict(4, &keep));
    assert!(m.evict(3, &keep));
    assert_eq!(m.files.keys().copied().collect::<Vec<_>>(), vec![1]);
    assert!(m.request(0));
}
