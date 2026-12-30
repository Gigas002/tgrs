//! Parser and serializer for Telegram Desktop `.tdesktop-palette` files.

use std::collections::{BTreeMap, HashSet};

use crate::ThemeError;

/// Parsed, alias-resolved Telegram Desktop palette mapping variable names to `#rrggbb` or `#rrggbbaa`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Palette {
    /// Resolved lowercase hex colors keyed by official Telegram Desktop token name.
    pub colors: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
enum RawValue {
    Color(String),
    Alias(String),
}

/// Strips `//` line comments and `/* ... */` block comments from `.tdesktop-palette` source.
fn strip_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            if i + 1 < bytes.len() {
                i += 2;
            } else {
                i = bytes.len();
            }
        } else {
            let ch = src[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Validates and normalizes `#rgb`, `#rrggbb`, or `#rrggbbaa` into lowercase `#rrggbb[aa]`.
pub fn normalize_hex_color(raw: &str) -> Option<String> {
    let hex = raw.trim().strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let b = hex.as_bytes();
            let expanded = format!(
                "#{0}{0}{1}{1}{2}{2}",
                (b[0] as char).to_ascii_lowercase(),
                (b[1] as char).to_ascii_lowercase(),
                (b[2] as char).to_ascii_lowercase(),
            );
            Some(expanded)
        }
        6 | 8 => Some(format!("#{}", hex.to_ascii_lowercase())),
        _ => None,
    }
}

/// Parses a `.tdesktop-palette` text into a resolved [`Palette`].
pub fn parse_palette(src: &str) -> Result<Palette, ThemeError> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let cleaned = strip_comments(src);
    let mut raw: BTreeMap<String, (usize, RawValue)> = BTreeMap::new();

    for (idx, raw_line) in cleaned.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        // Multiple statements may appear separated by `;` on a single line.
        for stmt in line.split(';') {
            let stmt = stmt.trim();
            if stmt.is_empty() {
                continue;
            }
            let Some((key, val)) = stmt.split_once(':') else {
                return Err(ThemeError::PaletteSyntax {
                    line: line_no,
                    reason: format!("expected `key: value;`, got `{stmt}`"),
                });
            };
            let key = key.trim();
            let val = val.trim();
            if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err(ThemeError::PaletteSyntax {
                    line: line_no,
                    reason: format!("invalid palette key `{key}`"),
                });
            }
            let parsed_val = if val.starts_with('#') {
                let hex = normalize_hex_color(val).ok_or_else(|| ThemeError::PaletteSyntax {
                    line: line_no,
                    reason: format!("invalid hex color `{val}` for `{key}`"),
                })?;
                RawValue::Color(hex)
            } else if !val.is_empty() && val.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                RawValue::Alias(val.to_owned())
            } else {
                return Err(ThemeError::PaletteSyntax {
                    line: line_no,
                    reason: format!("invalid palette value `{val}` for `{key}`"),
                });
            };
            raw.insert(key.to_owned(), (line_no, parsed_val));
        }
    }

    if raw.is_empty() {
        return Err(ThemeError::PaletteSyntax {
            line: 1,
            reason: "palette defines no colors".to_owned(),
        });
    }

    let mut resolved: BTreeMap<String, String> = BTreeMap::new();
    let mut chain: Vec<&str> = Vec::new();
    let mut visiting: HashSet<&str> = HashSet::new();
    for key in raw.keys() {
        if resolved.contains_key(key) {
            continue;
        }
        chain.clear();
        visiting.clear();
        let mut current: &str = key.as_str();
        let final_color = loop {
            if let Some(color) = resolved.get(current) {
                break color.clone();
            }
            if !visiting.insert(current) {
                return Err(ThemeError::AliasCycle {
                    name: current.to_owned(),
                });
            }
            chain.push(current);
            let Some((_, val)) = raw.get(current) else {
                return Err(ThemeError::UnknownAlias {
                    name: current.to_owned(),
                });
            };
            match val {
                RawValue::Color(hex) => break hex.clone(),
                RawValue::Alias(target) => current = target.as_str(),
            }
        };
        for member in &chain {
            resolved.insert((*member).to_owned(), final_color.clone());
        }
    }
    Ok(Palette { colors: resolved })
}

/// Serializes a [`Palette`] into deterministic `.tdesktop-palette` format.
pub fn serialize_palette(palette: &Palette) -> String {
    let mut out = String::new();
    out.push_str("// Generated by tgrs-tdesktop-theme\n");
    for (k, v) in &palette.colors {
        out.push_str(k);
        out.push_str(": ");
        out.push_str(v);
        out.push_str(";\n");
    }
    out
}

#[cfg(test)]
mod tests;
