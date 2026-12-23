//! The clipboard for egui's text boxes, which reach only their own app without egui's
//! `clipboard` feature: that one brings X11 in.

use egui::{Context, FullOutput, OutputCommand, Plugin};
use tgrs_app::clipboard;

/// Puts what egui copies on the desktop's clipboard.
#[derive(Debug, Default)]
pub struct Copying;

impl Plugin for Copying {
    fn debug_name(&self) -> &'static str {
        "tgrs-copying"
    }

    fn output_hook(&mut self, _: &Context, output: &mut FullOutput) {
        if let Some(text) = take_copied(output)
            && let Err(e) = clipboard::set_text(text)
        {
            tracing::warn!("can't copy: {e}");
        }
    }
}

/// The last text egui wants copied, which it then no longer does itself.
fn take_copied(output: &mut FullOutput) -> Option<String> {
    let commands = &mut output.platform_output.commands;
    commands
        .extract_if(.., |command| matches!(command, OutputCommand::CopyText(_)))
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => Some(text),
            _ => None,
        })
        .last()
}

#[cfg(test)]
mod tests;
