use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use super::*;

/// The `.rs` files under `dir`.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// The name `text` starts with, and what follows it.
fn name(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .unwrap_or(text.len());
    text.split_at(end)
}

/// The names of the arguments in the text after a key, up to the macro's closing
/// parenthesis.
fn arguments(text: &str) -> BTreeSet<String> {
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    let mut names = BTreeSet::new();
    for (at, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                let (name, rest) = name(text[at + 1..].trim_start());
                if rest.trim_start().starts_with('=') {
                    names.insert(name.to_owned());
                }
            }
            _ => {}
        }
    }
    names
}

/// Every `t!` of the workspace: the key, its arguments and the file it is in.
fn uses() -> Vec<(String, BTreeSet<String>, PathBuf)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for entry in fs::read_dir(crates).unwrap() {
        let src = entry.unwrap().path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    let mut uses = Vec::new();
    for file in files {
        if file.ends_with("i18n/mod.rs") || file.ends_with("i18n/tests.rs") {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        for (at, _) in text.match_indices("t!(") {
            if text[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let Some(rest) = text[at + 3..].trim_start().strip_prefix('"') else {
                continue;
            };
            let (key, rest) = rest.split_once('"').unwrap();
            uses.push((key.to_owned(), arguments(rest), file.clone()));
        }
    }
    uses
}

/// The messages of the English files, with the arguments each one names.
fn messages() -> BTreeMap<String, BTreeSet<String>> {
    let mut messages: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (file, text) in ENGLISH {
        let mut key = None;
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            if let Some(found) = keys_of(line).next() {
                assert!(
                    messages.insert(found.to_owned(), BTreeSet::new()).is_none(),
                    "{file}.ftl: `{found}` is there twice"
                );
                key = Some(found);
            }
            let Some(names) = key.and_then(|key| messages.get_mut(key)) else {
                continue;
            };
            names.extend(line.split('$').skip(1).map(|rest| name(rest).0.to_owned()));
        }
    }
    messages
}

#[test]
fn every_text_used_exists_with_its_arguments() {
    let messages = messages();
    let wrong: Vec<String> = uses()
        .into_iter()
        .filter(|(key, arguments, _)| messages.get(key) != Some(arguments))
        .map(|(key, arguments, file)| {
            let there = messages.get(&key);
            format!("{}: `{key}` {arguments:?}, not {there:?}", file.display())
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_message_is_used() {
    let used: BTreeSet<String> = uses().into_iter().map(|(key, ..)| key).collect();
    let unused: Vec<String> = messages()
        .into_keys()
        .filter(|key| !used.contains(key))
        .collect();
    assert!(unused.is_empty(), "unused: {}", unused.join(", "));
}

#[test]
fn every_message_can_be_written_out() {
    for (key, names) in messages() {
        let args = FluentArgs::from_iter(names.iter().map(|name| (name.as_str(), "1")));
        assert!(TEXTS.format(&key, Some(&args)).is_some(), "{key}");
        assert_eq!(TEXTS.plain.contains_key(&key), names.is_empty(), "{key}");
    }
}

#[test]
fn a_number_chooses_the_plural() {
    assert_eq!(crate::t!("storage-files", count = 1), "1 file");
    assert_eq!(crate::t!("storage-files", count = 3), "3 files");
}

#[test]
fn an_unknown_key_is_shown_itself() {
    assert_eq!(text("no-such-text"), "no-such-text");
    assert_eq!(
        text_with("no-such-text", [("a", "b".value())]),
        "no-such-text"
    );
}
