//! Programs that tgrs runs in the background.

use std::os::windows::process::CommandExt as _;
use std::process::Command;

/// `CREATE_NO_WINDOW` of `CreateProcess`.
const NO_WINDOW: u32 = 0x0800_0000;

/// Runs `command` without a window of its own: a program for the terminal gets one when the
/// program that starts it has none.
pub fn without_window(command: &mut Command) -> &mut Command {
    command.creation_flags(NO_WINDOW)
}
