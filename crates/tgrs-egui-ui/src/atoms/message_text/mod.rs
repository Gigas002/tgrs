//! A message's text: styled, wrapped, and selectable with the mouse. What is selected is the
//! caller's to decide; the text says where the mouse is.

use std::{ops::Range, sync::Arc};

use egui::{
    Color32, CursorIcon, Galley, Role, Sense, Stroke, TextFormat, Ui, WidgetInfo,
    text::{CCursor, CCursorRange, LayoutJob},
    text_selection::visuals::paint_text_selection,
};

use super::{
    press::presses,
    text_box::{byte_at, char_at},
};
use crate::tokens::{NightPalette as P, Typeface, bold};

/// How a stretch of the text looks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StyledRun {
    /// Its bytes.
    pub range: Range<usize>,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// Dimmed, a quote.
    pub dim: bool,
    /// Code.
    pub code: bool,
    /// A link.
    pub link: bool,
    /// A mention or a hashtag.
    pub mention: bool,
    /// Hidden until shown.
    pub spoiler: bool,
}

/// A message's text.
#[derive(Debug, Clone, Default)]
pub struct MessageText<'a> {
    /// The text.
    pub text: &'a str,
    /// Its styled stretches, in order and apart from each other.
    pub runs: &'a [StyledRun],
    /// Spoilers are shown.
    pub spoilers: bool,
    /// The selected bytes.
    pub selection: Option<Range<usize>>,
    /// The mouse button is down since a press on it.
    pub dragging: bool,
    /// Its color, if not the usual one.
    pub color: Option<Color32>,
}

/// What the mouse did, at a byte of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEvent {
    /// The left button went down at `at`, for the `clicks`th time.
    Press {
        /// The byte.
        at: usize,
        /// 2 for a double click.
        clicks: usize,
    },
    /// The mouse moved to this byte with the button down.
    Drag(usize),
    /// The button went up, and in the same moment the mouse moved to this byte.
    Release(Option<usize>),
}

/// The look of the text outside of the styled runs, or of `run`.
fn format(run: Option<&StyledRun>, props: &MessageText<'_>) -> TextFormat {
    let plain = StyledRun::default();
    let run = run.unwrap_or(&plain);
    let font_id = match (run.code, run.bold) {
        (true, _) => Typeface::code(),
        (false, true) => bold(Typeface::message()),
        (false, false) => Typeface::message(),
    };
    let size = font_id.size;
    let mut color = if run.link || run.mention {
        P::accent_text()
    } else {
        props.color.unwrap_or_else(P::text_primary)
    };
    if run.dim {
        color = color.gamma_multiply(0.72);
    }
    let line = |on: bool| match on {
        true => Stroke::new(1.0, color),
        false => Stroke::NONE,
    };
    let mut format = TextFormat {
        font_id,
        color,
        italics: run.italic,
        underline: line(run.underline || run.link),
        strikethrough: line(run.strikethrough),
        background: if run.code {
            P::code_bg()
        } else {
            Color32::TRANSPARENT
        },
        line_height: Some((size * 1.43).round()),
        ..Default::default()
    };
    if run.spoiler && !props.spoilers {
        format.color = P::spoiler();
        format.background = P::spoiler();
        format.underline = Stroke::NONE;
        format.strikethrough = Stroke::NONE;
    }
    format
}

/// The text cut into its styled runs and what is between them.
fn job(props: &MessageText<'_>, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let mut done = 0;
    for run in props.runs {
        let (Some(before), Some(styled)) = (
            props.text.get(done..run.range.start),
            props.text.get(run.range.clone()),
        ) else {
            continue;
        };
        if !before.is_empty() {
            job.append(before, 0.0, format(None, props));
        }
        job.append(styled, 0.0, format(Some(run), props));
        done = run.range.end;
    }
    job.append(&props.text[done..], 0.0, format(None, props));
    job
}

/// Draws the text as wide as it needs; what the mouse did on it.
pub fn message_text(ui: &mut Ui, props: MessageText<'_>) -> Option<TextEvent> {
    let mut galley: Arc<Galley> = ui.fonts_mut(|f| f.layout_job(job(&props, ui.available_width())));
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click_and_drag());
    let (enabled, label) = (ui.is_enabled(), props.text);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, enabled, label));

    if ui.is_rect_visible(rect) {
        if let Some(selected) = props.selection.clone().filter(|range| !range.is_empty()) {
            let [start, end] =
                [selected.start, selected.end].map(|at| CCursor::new(char_at(props.text, at)));
            let range = CCursorRange::two(start, end);
            paint_text_selection(&mut galley, ui.visuals(), &range, None);
        }
        ui.painter()
            .galley(rect.min, Arc::clone(&galley), P::text_primary());
    }
    if response.hovered() {
        ui.set_cursor_icon(CursorIcon::Text);
    }

    // Measured, not drawn
    if ui.is_sizing_pass() {
        return None;
    }
    let (pointer, moved, released, ctrl) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.delta() != egui::Vec2::ZERO,
            i.pointer.primary_released(),
            i.modifiers.ctrl,
        )
    });
    let at = |pos: egui::Pos2| {
        let cursor = galley.cursor_from_pos(pos - rect.min);
        byte_at(props.text, cursor.index.0)
    };
    if props.dragging {
        return match pointer {
            _ if released => Some(TextEvent::Release(pointer.filter(|_| moved).map(at))),
            Some(pos) if moved => Some(TextEvent::Drag(at(pos))),
            _ => None,
        };
    }
    let clicks = presses(ui.ctx());
    if clicks > 0 && !ctrl && response.is_pointer_button_down_on() {
        return pointer.map(|pos| TextEvent::Press {
            at: at(pos),
            clicks,
        });
    }
    None
}

#[cfg(test)]
mod tests;
