use super::{SyntaxTokenKind, highlight_code};

#[test]
fn highlights_rust_keywords_types_strings_macros_and_comments() {
    let src = "fn main() {\n    let x: u32 = 42;\n    println!(\"hi\"); // ok\n}";
    let spans = highlight_code("rust", src);
    assert_eq!(spans.first().map(|s| s.range.start), Some(0));
    assert_eq!(spans.last().map(|s| s.range.end), Some(src.len()));

    let kind_of = |needle: &str| {
        let start = src.find(needle).unwrap();
        spans
            .iter()
            .find(|s| s.range.start <= start && s.range.end > start)
            .map(|s| s.kind)
    };
    assert_eq!(kind_of("fn"), Some(SyntaxTokenKind::Keyword));
    assert_eq!(kind_of("u32"), Some(SyntaxTokenKind::Type));
    assert_eq!(kind_of("42"), Some(SyntaxTokenKind::Number));
    assert_eq!(kind_of("println!"), Some(SyntaxTokenKind::Macro));
    assert_eq!(kind_of("\"hi\""), Some(SyntaxTokenKind::String));
    assert_eq!(kind_of("// ok"), Some(SyntaxTokenKind::Comment));
}

#[test]
fn highlights_python_sql_diff_and_html_safely() {
    let py = "def greet(name):\n    # say hi\n    return 'hello'\n";
    let spans = highlight_code("py", py);
    assert!(
        spans
            .iter()
            .any(|s| s.kind == SyntaxTokenKind::Keyword && &py[s.range.clone()] == "def")
    );
    assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::Comment));
    assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::String));

    let sql = "select id from users -- all\n";
    let spans = highlight_code("SQL", sql);
    assert!(
        spans
            .iter()
            .any(|s| s.kind == SyntaxTokenKind::Keyword && &sql[s.range.clone()] == "select")
    );
    assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::Comment));

    let diff = "@@ -1 +1 @@\n-old\n+new\n";
    let spans = highlight_code("diff", diff);
    assert_eq!(spans[0].kind, SyntaxTokenKind::Macro);
    assert_eq!(spans[1].kind, SyntaxTokenKind::DiffDel);
    assert_eq!(spans[2].kind, SyntaxTokenKind::DiffAdd);

    let html = "<!-- c --><a href=\"https://x\">hi</a>";
    let spans = highlight_code("html", html);
    assert_eq!(spans[0].kind, SyntaxTokenKind::Comment);
    assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::Keyword));
    assert!(spans.iter().any(|s| s.kind == SyntaxTokenKind::String));
}

#[test]
fn handles_empty_unterminated_and_unicode_input_without_panicking() {
    assert!(highlight_code("rust", "").is_empty());
    for (lang, sample) in [
        ("rust", "/* unterminated 日本語 🦀"),
        ("python", "\"unterminated 'quote"),
        ("html", "<!-- open"),
        ("toml", "[section]\nkey = \"val\""),
        ("unknown", "let 日本語 = 1;"),
    ] {
        let spans = highlight_code(lang, sample);
        let covered: usize = spans.iter().map(|s| s.range.len()).sum();
        assert_eq!(covered, sample.len(), "failed for {lang}");
        for s in &spans {
            assert!(sample.is_char_boundary(s.range.start));
            assert!(sample.is_char_boundary(s.range.end));
        }
    }
}

#[test]
fn split_spans_by_line_preserves_multiline_tokens() {
    let code = "/* line one\nline two */\nlet x = 1;";
    let spans = highlight_code("rust", code);
    let lines = super::split_spans_by_line(code, &spans);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], vec![("/* line one", SyntaxTokenKind::Comment)]);
    assert_eq!(lines[1], vec![("line two */", SyntaxTokenKind::Comment)]);
    assert_eq!(lines[2][0], ("let", SyntaxTokenKind::Keyword));
}
