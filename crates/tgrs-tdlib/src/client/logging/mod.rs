//! TDLib's log, set up before the first client starts.

use serde_json::json;
use tdlib_rs::execute;

use super::{TdError, TdLogging};

/// Sets TDLib's log verbosity and log file for every client. Called before the
/// first client is created, so TDLib doesn't log its start-up to the terminal.
pub fn configure_logging(logging: &TdLogging) -> Result<(), TdError> {
    execute(json!({
        "@type": "setLogVerbosityLevel",
        "new_verbosity_level": logging.verbosity_level,
    }))?;
    execute(json!({
        "@type": "setLogStream",
        "log_stream": {
            "@type": "logStreamFile",
            "path": logging.path.to_string_lossy(),
            "max_file_size": 1_i64 << 27,
            "redirect_stderr": logging.redirect_stderr,
        },
    }))?;
    Ok(())
}
