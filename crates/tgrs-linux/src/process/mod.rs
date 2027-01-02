//! Programs that tgrs runs in the background.

use std::process::Command;

/// Runs `command` without a window of its own: on Linux, no program gets one by itself.
pub fn without_window(command: &mut Command) -> &mut Command {
    command
}
