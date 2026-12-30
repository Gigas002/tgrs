//! Zero-dependency lexical syntax highlighter for fenced code blocks in messages.
//!
//! Produces deterministic byte-range [`SyntaxSpan`] tokens across common programming
//! and data languages so every frontend (Rune, GPUI, Ratatui, Xilem) renders
//! consistent code highlighting without heavy grammar dependencies.

use std::ops::Range;

/// Semantic token class for syntax-highlighted code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxTokenKind {
    /// Default uncolored source text.
    Plain,
    /// Language keyword (`fn`, `if`, `return`, `SELECT`, etc.).
    Keyword,
    /// String or character literal.
    String,
    /// Line or block comment.
    Comment,
    /// Numeric literal.
    Number,
    /// Built-in or capitalized type identifier.
    Type,
    /// Macro, attribute, decorator, or preprocessor directive.
    Macro,
    /// Diff addition line (`+...`).
    DiffAdd,
    /// Diff deletion line (`-...`).
    DiffDel,
    /// Operator or punctuation token.
    Punctuation,
}

/// One byte range of source code tagged with a [`SyntaxTokenKind`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxSpan {
    /// Byte range within the input `&str`.
    pub range: Range<usize>,
    /// Semantic token class.
    pub kind: SyntaxTokenKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    Rust,
    CFamily,
    Python,
    JsTs,
    Go,
    Shell,
    Sql,
    Json,
    Toml,
    Yaml,
    Html,
    Css,
    Markdown,
    Diff,
    Generic,
}

fn detect_lang(language: &str) -> Lang {
    match language.trim().to_ascii_lowercase().as_str() {
        "rs" | "rust" => Lang::Rust,
        "c" | "h" | "cc" | "cpp" | "cxx" | "c++" | "hpp" | "hxx" | "java" | "cs" | "csharp" => {
            Lang::CFamily
        }
        "py" | "python" | "python3" => Lang::Python,
        "js" | "jsx" | "mjs" | "cjs" | "javascript" | "ts" | "tsx" | "typescript" => Lang::JsTs,
        "go" | "golang" => Lang::Go,
        "sh" | "bash" | "zsh" | "shell" | "fish" => Lang::Shell,
        "sql" | "sqlite" | "postgres" | "postgresql" | "mysql" => Lang::Sql,
        "json" | "jsonc" => Lang::Json,
        "toml" => Lang::Toml,
        "yaml" | "yml" => Lang::Yaml,
        "html" | "htm" | "xml" | "svg" => Lang::Html,
        "css" | "scss" | "less" => Lang::Css,
        "md" | "markdown" => Lang::Markdown,
        "diff" | "patch" => Lang::Diff,
        _ => Lang::Generic,
    }
}

fn is_keyword(lang: Lang, word: &str) -> bool {
    let list: &[&str] = match lang {
        Lang::Rust => &[
            "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
            "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
            "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super",
            "trait", "true", "type", "unsafe", "use", "where", "while",
        ],
        Lang::CFamily => &[
            "auto",
            "bool",
            "break",
            "case",
            "catch",
            "char",
            "class",
            "const",
            "constexpr",
            "continue",
            "default",
            "delete",
            "do",
            "double",
            "else",
            "enum",
            "explicit",
            "extern",
            "false",
            "float",
            "for",
            "if",
            "inline",
            "int",
            "long",
            "namespace",
            "new",
            "noexcept",
            "null",
            "nullptr",
            "override",
            "private",
            "protected",
            "public",
            "return",
            "short",
            "signed",
            "sizeof",
            "static",
            "struct",
            "switch",
            "template",
            "this",
            "throw",
            "true",
            "try",
            "typedef",
            "typename",
            "unsigned",
            "using",
            "virtual",
            "void",
            "while",
        ],
        Lang::Python => &[
            "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
            "elif", "else", "except", "False", "finally", "for", "from", "global", "if", "import",
            "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return",
            "True", "try", "while", "with", "yield",
        ],
        Lang::JsTs => &[
            "as",
            "async",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "default",
            "delete",
            "do",
            "else",
            "enum",
            "export",
            "extends",
            "false",
            "finally",
            "for",
            "from",
            "function",
            "if",
            "implements",
            "import",
            "in",
            "instanceof",
            "interface",
            "let",
            "new",
            "null",
            "of",
            "private",
            "protected",
            "public",
            "readonly",
            "return",
            "static",
            "super",
            "switch",
            "this",
            "throw",
            "true",
            "try",
            "type",
            "typeof",
            "undefined",
            "var",
            "void",
            "while",
            "yield",
        ],
        Lang::Go => &[
            "break",
            "case",
            "chan",
            "const",
            "continue",
            "default",
            "defer",
            "else",
            "fallthrough",
            "false",
            "for",
            "func",
            "go",
            "goto",
            "if",
            "import",
            "interface",
            "map",
            "nil",
            "package",
            "range",
            "return",
            "select",
            "struct",
            "switch",
            "true",
            "type",
            "var",
        ],
        Lang::Shell => &[
            "case", "do", "done", "elif", "else", "esac", "export", "fi", "for", "function", "if",
            "in", "local", "return", "set", "then", "unset", "until", "while",
        ],
        Lang::Sql => {
            let upper = word.to_ascii_uppercase();
            return matches!(
                upper.as_str(),
                "ADD"
                    | "ALL"
                    | "ALTER"
                    | "AND"
                    | "AS"
                    | "ASC"
                    | "BEGIN"
                    | "BETWEEN"
                    | "BY"
                    | "CASE"
                    | "COMMIT"
                    | "CREATE"
                    | "DELETE"
                    | "DESC"
                    | "DISTINCT"
                    | "DROP"
                    | "ELSE"
                    | "END"
                    | "EXISTS"
                    | "FROM"
                    | "GROUP"
                    | "HAVING"
                    | "IF"
                    | "IN"
                    | "INDEX"
                    | "INNER"
                    | "INSERT"
                    | "INTO"
                    | "IS"
                    | "JOIN"
                    | "KEY"
                    | "LEFT"
                    | "LIKE"
                    | "LIMIT"
                    | "NOT"
                    | "NULL"
                    | "OFFSET"
                    | "ON"
                    | "OR"
                    | "ORDER"
                    | "OUTER"
                    | "PRIMARY"
                    | "ROLLBACK"
                    | "SELECT"
                    | "SET"
                    | "TABLE"
                    | "THEN"
                    | "UNION"
                    | "UNIQUE"
                    | "UPDATE"
                    | "VALUES"
                    | "WHEN"
                    | "WHERE"
            );
        }
        Lang::Json | Lang::Toml | Lang::Yaml => &["true", "false", "null", "yes", "no"],
        Lang::Css => &[
            "important",
            "auto",
            "none",
            "inherit",
            "initial",
            "flex",
            "grid",
            "block",
            "inline",
            "solid",
            "relative",
            "absolute",
            "fixed",
        ],
        Lang::Html | Lang::Markdown | Lang::Diff => &[],
        Lang::Generic => &[
            "if", "else", "for", "while", "return", "fn", "func", "def", "class", "struct", "let",
            "const", "var", "true", "false", "null", "None",
        ],
    };
    list.contains(&word)
}

fn is_builtin_type(lang: Lang, word: &str) -> bool {
    match lang {
        Lang::Rust => matches!(
            word,
            "bool"
                | "char"
                | "str"
                | "i8"
                | "i16"
                | "i32"
                | "i64"
                | "i128"
                | "isize"
                | "u8"
                | "u16"
                | "u32"
                | "u64"
                | "u128"
                | "usize"
                | "f32"
                | "f64"
                | "String"
                | "Vec"
                | "Option"
                | "Result"
                | "Box"
                | "Arc"
                | "Rc"
        ),
        Lang::Go => matches!(
            word,
            "any"
                | "bool"
                | "byte"
                | "error"
                | "float32"
                | "float64"
                | "int"
                | "int8"
                | "int16"
                | "int32"
                | "int64"
                | "rune"
                | "string"
                | "uint"
                | "uint8"
                | "uint16"
                | "uint32"
                | "uint64"
                | "uintptr"
        ),
        Lang::JsTs => matches!(
            word,
            "string" | "number" | "boolean" | "any" | "unknown" | "never"
        ),
        _ => {
            word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && word.chars().any(|c| c.is_ascii_lowercase())
        }
    }
}

fn hash_comment(lang: Lang) -> bool {
    matches!(
        lang,
        Lang::Python | Lang::Shell | Lang::Toml | Lang::Yaml | Lang::Generic
    )
}

fn slash_comment(lang: Lang) -> bool {
    matches!(
        lang,
        Lang::Rust | Lang::CFamily | Lang::JsTs | Lang::Go | Lang::Json | Lang::Css | Lang::Generic
    )
}

fn push_span(out: &mut Vec<SyntaxSpan>, range: Range<usize>, kind: SyntaxTokenKind) {
    if range.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.kind == kind
        && last.range.end == range.start
    {
        last.range.end = range.end;
        return;
    }
    out.push(SyntaxSpan { range, kind });
}

fn highlight_diff(code: &str) -> Vec<SyntaxSpan> {
    let mut out = Vec::new();
    let mut offset = 0;
    for chunk in code.split_inclusive('\n') {
        let len = chunk.len();
        let kind =
            if chunk.starts_with("+++") || chunk.starts_with("---") || chunk.starts_with("@@") {
                SyntaxTokenKind::Macro
            } else if chunk.starts_with('+') {
                SyntaxTokenKind::DiffAdd
            } else if chunk.starts_with('-') {
                SyntaxTokenKind::DiffDel
            } else {
                SyntaxTokenKind::Plain
            };
        push_span(&mut out, offset..offset + len, kind);
        offset += len;
    }
    out
}

fn highlight_html(code: &str) -> Vec<SyntaxSpan> {
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if code[i..].starts_with("<!--") {
            let start = i;
            i = code[i + 4..]
                .find("-->")
                .map_or(bytes.len(), |end| i + 4 + end + 3);
            push_span(&mut out, start..i, SyntaxTokenKind::Comment);
        } else if bytes[i] == b'<' {
            let start = i;
            i += 1;
            if i < bytes.len() && (bytes[i] == b'/' || bytes[i] == b'!' || bytes[i] == b'?') {
                i += 1;
            }
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'-' | b'_' | b':'))
            {
                i += 1;
            }
            push_span(&mut out, start..i, SyntaxTokenKind::Keyword);
        } else if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != q {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            push_span(&mut out, start..i, SyntaxTokenKind::String);
        } else {
            let ch = code[i..].chars().next().unwrap();
            let next = i + ch.len_utf8();
            let kind = if bytes[i] == b'>' || bytes[i] == b'=' {
                SyntaxTokenKind::Punctuation
            } else {
                SyntaxTokenKind::Plain
            };
            push_span(&mut out, i..next, kind);
            i = next;
        }
    }
    out
}

/// Tokenizes `code` according to `language` (case-insensitive name or alias).
///
/// Always returns contiguous non-overlapping spans covering `0..code.len()` with zero panics
/// on malformed or incomplete code snippets.
pub fn highlight_code(language: &str, code: &str) -> Vec<SyntaxSpan> {
    if code.is_empty() {
        return Vec::new();
    }
    let lang = detect_lang(language);
    if lang == Lang::Diff {
        return highlight_diff(code);
    }
    if lang == Lang::Html {
        return highlight_html(code);
    }

    let bytes = code.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let rest = &code[i..];

        // Line comments: //, -- (SQL), # (Python/Shell/TOML/YAML)
        if (slash_comment(lang) && rest.starts_with("//"))
            || (lang == Lang::Sql && rest.starts_with("--"))
            || (hash_comment(lang) && bytes[i] == b'#')
        {
            let start = i;
            i = rest.find('\n').map_or(bytes.len(), |nl| i + nl);
            push_span(&mut out, start..i, SyntaxTokenKind::Comment);
            continue;
        }

        // Block comments /* ... */
        if slash_comment(lang) && rest.starts_with("/*") {
            let start = i;
            i = rest[2..]
                .find("*/")
                .map_or(bytes.len(), |end| i + 2 + end + 2);
            push_span(&mut out, start..i, SyntaxTokenKind::Comment);
            continue;
        }

        // Preprocessor / attributes / decorators / TOML section headers / Markdown headings
        if (lang == Lang::CFamily && bytes[i] == b'#')
            || (lang == Lang::Rust && (rest.starts_with("#[") || rest.starts_with("#![")))
            || (lang == Lang::Python && bytes[i] == b'@')
            || (lang == Lang::Markdown && bytes[i] == b'#' && (i == 0 || bytes[i - 1] == b'\n'))
        {
            let start = i;
            i = rest.find('\n').map_or(bytes.len(), |nl| i + nl);
            push_span(&mut out, start..i, SyntaxTokenKind::Macro);
            continue;
        }
        if lang == Lang::Toml && bytes[i] == b'[' && (i == 0 || bytes[i - 1] == b'\n') {
            let start = i;
            i = rest.find('\n').map_or(bytes.len(), |nl| i + nl);
            push_span(&mut out, start..i, SyntaxTokenKind::Keyword);
            continue;
        }

        // Strings: "...", '...', `...`
        let is_quote = bytes[i] == b'"'
            || (bytes[i] == b'\'' && lang != Lang::Rust)
            || (bytes[i] == b'`' && matches!(lang, Lang::JsTs | Lang::Go | Lang::Markdown));
        if is_quote {
            let quote = bytes[i];
            let start = i;
            i += 1;
            let mut escaped = false;
            while i < bytes.len() {
                let b = bytes[i];
                if escaped {
                    escaped = false;
                    i += 1;
                    continue;
                }
                if b == b'\\' && quote != b'`' {
                    escaped = true;
                    i += 1;
                    continue;
                }
                if b == quote {
                    i += 1;
                    break;
                }
                if b == b'\n' && quote != b'`' {
                    break;
                }
                i += 1;
            }
            push_span(&mut out, start..i, SyntaxTokenKind::String);
            continue;
        }

        // Numbers
        if bytes[i].is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'.' | b'_'))
            {
                i += 1;
            }
            push_span(&mut out, start..i, SyntaxTokenKind::Number);
            continue;
        }

        // Identifiers / keywords / types / Rust macros
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &code[start..i];
            let kind = if lang == Lang::Rust && i < bytes.len() && bytes[i] == b'!' {
                i += 1;
                SyntaxTokenKind::Macro
            } else if is_keyword(lang, word) {
                SyntaxTokenKind::Keyword
            } else if is_builtin_type(lang, word) {
                SyntaxTokenKind::Type
            } else {
                SyntaxTokenKind::Plain
            };
            push_span(&mut out, start..i, kind);
            continue;
        }

        // Single UTF-8 character fallback
        let ch = rest.chars().next().unwrap();
        let next = i + ch.len_utf8();
        let kind = if ch.is_ascii_punctuation() {
            SyntaxTokenKind::Punctuation
        } else {
            SyntaxTokenKind::Plain
        };
        push_span(&mut out, i..next, kind);
        i = next;
    }

    out
}

/// Splits precomputed `spans` (covering `code`) into per-line `(slice, kind)` rows
/// in a single O(N) pass so renderers never re-run [`highlight_code`] per line or per frame.
pub fn split_spans_by_line<'a>(
    code: &'a str,
    spans: &[SyntaxSpan],
) -> Vec<Vec<(&'a str, SyntaxTokenKind)>> {
    let mut lines: Vec<Vec<(&'a str, SyntaxTokenKind)>> = vec![Vec::new()];
    for span in spans {
        let Some(slice) = code.get(span.range.clone()) else {
            continue;
        };
        let mut parts = slice.split('\n');
        if let Some(first) = parts.next()
            && !first.is_empty()
        {
            lines.last_mut().unwrap().push((first, span.kind));
        }
        for part in parts {
            lines.push(Vec::new());
            if !part.is_empty() {
                lines.last_mut().unwrap().push((part, span.kind));
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests;
