//! Backend-neutral client error type shared across all Telegram backends.

use std::fmt;

/// An error returned by a Telegram backend request or session operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientError {
    /// Numeric error code (Telegram RPC/TDLib code, or `0` for local errors).
    pub code: i32,
    /// Human-readable description of the failure.
    pub message: String,
}

impl ClientError {
    /// Creates an error with a code and message.
    pub fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// Creates a local error when a requested backend or capability is unavailable.
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(0, message)
    }
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.code != 0 {
            write!(f, "{} (code {})", self.message, self.code)
        } else {
            f.write_str(&self.message)
        }
    }
}

impl std::error::Error for ClientError {}

#[cfg(test)]
mod tests;
