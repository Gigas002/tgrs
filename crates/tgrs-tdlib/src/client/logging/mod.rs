//! TDLib's log, set up before the first client starts.

use serde_json::json;
use tdlib_rs::execute;
use tgrs_core::{client::TdLogging, model::ClientError};

use crate::convert::client_error_from_td;

/// Sets TDLib's log verbosity and log file for every client. Called before the
/// first client is created, so TDLib doesn't log its start-up to the terminal.
pub fn configure_logging(logging: &TdLogging) -> Result<(), ClientError> {
    execute(json!({
        "@type": "setLogVerbosityLevel",
        "new_verbosity_level": logging.verbosity_level,
    }))
    .map_err(client_error_from_td)?;
    execute(json!({
        "@type": "setLogStream",
        "log_stream": {
            "@type": "logStreamFile",
            "path": logging.path.to_string_lossy(),
            "max_file_size": 1_i64 << 27,
            "redirect_stderr": logging.redirect_stderr,
        },
    }))
    .map_err(client_error_from_td)?;
    Ok(())
}
