use super::*;

#[test]
fn names_windows_takes_for_something_else_are_changed() {
    assert_eq!(allowed_name(r"..\..\Startup\a.txt"), "_.._Startup_a.txt");
    assert_eq!(allowed_name(r"C:\a.txt"), "C__a.txt");
    assert_eq!(allowed_name("a.txt:stream"), "a.txt_stream");
    assert_eq!(allowed_name(" NUL."), "_NUL");
    assert_eq!(allowed_name("com1.txt"), "_com1.txt");
    assert_eq!(allowed_name("console.txt"), "console.txt");
}

#[test]
fn what_windows_runs_is_a_program() {
    for name in ["a.hta", "b.reg", "c.LNK", "d.exe.", "e.bat . ", "f.sh"] {
        assert!(is_executable_type(Path::new(name)), "{name}");
    }
    assert!(!is_executable_type(Path::new("photo.jpg")));
}

#[test]
fn a_uri_has_the_drive_after_a_slash() {
    assert_eq!(
        file_uri(Path::new(r"D:\100% #1?a=b.png")),
        "file:///D:/100%25 %231%3Fa=b.png"
    );
    assert_eq!(
        file_uri(Path::new(r"\\server\share\a.png")),
        "file://server/share/a.png"
    );
    assert_eq!(uri_path("/D:/a.png"), Some("D:/a.png"));
    // Without a drive, and on another computer
    assert_eq!(uri_path("/home/me/a.jpg"), None);
    assert_eq!(uri_path("///server/a.jpg"), None);
}

#[test]
fn allowed_name_replaces_slashes_controls_and_never_returns_empty() {
    assert_eq!(allowed_name("a/b\x00c.txt"), "a_b_c.txt");
    assert_eq!(allowed_name("...   "), "file");
}

#[test]
fn open_url_allows_only_safe_schemes() {
    for ok in [
        "https://telegram.org",
        "http://example.com/a?b=1",
        "mailto:user@example.com",
        "tel:+15551234567",
        "tg://resolve?domain=telegram",
    ] {
        assert!(validate_open_url(ok).is_ok(), "should allow {ok}");
    }
    for bad in [
        "",
        "-https://example.com",
        "file:///C:/Windows/System32/calc.exe",
        r"C:\Windows\System32\calc.exe",
        r"\\attacker\share\payload.exe",
        "ms-msdt:/id PCWDiagnostic",
        "javascript:alert(1)",
        "https://example.com\nfoo",
    ] {
        assert!(validate_open_url(bad).is_err(), "should reject {bad}");
    }
}
