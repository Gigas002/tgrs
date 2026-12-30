//! Opt-in Telegram Desktop (`.tdesktop-palette` / `.tdesktop-theme`) ↔ `theme.toml`
//! parser, bounded ZIP archive codec, and bidirectional color-token converter (`#75`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Bounded Store/Deflate ZIP reader & writer for `.tdesktop-theme` archives.
pub mod archive;
/// Bidirectional mapping between Telegram Desktop palette tokens and `tgrs` `theme.toml`.
pub mod convert;
/// Zero-panic `.tdesktop-palette` parser & serializer with variable alias resolution.
pub mod palette;

/// Errors raised while parsing or converting Telegram Desktop themes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ThemeError {
    /// A `.tdesktop-palette` line or value was syntactically invalid.
    #[error("invalid palette syntax at line {line}: {reason}")]
    PaletteSyntax {
        /// 1-based line number.
        line: usize,
        /// Human-readable description of the syntax error.
        reason: String,
    },
    /// A variable alias in `.tdesktop-palette` formed a cycle (e.g. `a: b; b: a;`).
    #[error("palette variable alias cycle involving `{name}`")]
    AliasCycle {
        /// Variable name where the cycle was detected.
        name: String,
    },
    /// A variable alias referenced an undefined variable name.
    #[error("unknown palette variable `{name}`")]
    UnknownAlias {
        /// Missing target variable name.
        name: String,
    },
    /// A `.tdesktop-theme` ZIP archive was truncated, malformed, or unsupported.
    #[error("invalid .tdesktop-theme archive: {0}")]
    InvalidArchive(String),
    /// A `.tdesktop-theme` ZIP archive exceeded safety bounds (zip-bomb protection).
    #[error("archive exceeds safety limits: {0}")]
    ArchiveLimitExceeded(String),
    /// A `.tdesktop-theme` archive did not contain `colors.tdesktop-theme`.
    #[error("archive is missing `colors.tdesktop-theme`")]
    MissingColorsFile,
    /// Compression or encoding of theme archive data failed.
    #[error("failed to encode theme archive: {0}")]
    Io(String),
}
