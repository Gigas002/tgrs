//! A long list of rows of any height that starts at its end, such as a chat's messages.
//! egui's own scroll area counts from the top, so it jumps when rows are added above; this
//! one remembers the row at the top of the view instead, and draws and measures only the
//! rows in view.

use std::ops::Range;

use egui::{CornerRadius, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use super::bubble::measure;
use crate::tokens::NightPalette;

/// Width of the scrollbar.
const BAR: f32 = 6.0;
/// The shortest the scrollbar's handle gets.
const BAR_MIN: f32 = 28.0;
/// A row's height until one was measured, for the scrollbar.
const GUESS: f32 = 60.0;

/// The row at the top of the view, and how much of it is above the view. A negative offset
/// leaves space above it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Top {
    row: usize,
    offset: f32,
}

/// Where a list is scrolled to, and how high its rows are.
#[derive(Debug, Default)]
pub struct ListState {
    heights: Vec<Option<f32>>,
    /// None at the end, where the list stays as it grows.
    top: Option<Top>,
    /// The row to bring into view.
    reveal: Option<usize>,
    /// The rows seen last.
    shown: Range<usize>,
    width: f32,
}

impl ListState {
    /// Starts over with `len` rows, at the end.
    pub fn reset(&mut self, len: usize) {
        *self = Self {
            heights: vec![None; len],
            width: self.width,
            ..Self::default()
        };
    }

    /// `new` rows took the place of `old` ones at `start`; what is in view stays there.
    pub fn splice(&mut self, start: usize, old: usize, new: usize) {
        let end = (start + old).min(self.heights.len());
        if let Some(top) = &mut self.top
            && top.row >= start
        {
            if top.row < end {
                // The row at the top is gone: hold on to the first one after the change
                let above: f32 = self.heights[top.row..end]
                    .iter()
                    .map(|h| h.unwrap_or(GUESS))
                    .sum();
                top.offset -= above;
                top.row = end;
            }
            top.row = top.row - (end - start) + new;
        }
        self.heights
            .splice(start.min(end)..end, std::iter::repeat_n(None, new));
        if let Some(top) = self.top
            && top.row >= self.heights.len()
        {
            self.top = None;
        }
    }

    /// Forgets how high `row` is: what it shows changed.
    pub fn changed(&mut self, row: usize) {
        if let Some(height) = self.heights.get_mut(row) {
            *height = None;
        }
    }

    /// Forgets how high every row is: all look different now. What is in view stays there.
    pub fn changed_all(&mut self) {
        self.heights.fill(None);
    }

    /// Brings `row` into view when the list is drawn next.
    pub fn reveal(&mut self, row: usize) {
        self.reveal = Some(row);
    }

    /// Goes to the end.
    pub fn to_end(&mut self) {
        self.top = None;
        self.reveal = None;
    }

    /// Whether nothing is below what is in view.
    pub fn is_at_end(&self) -> bool {
        self.top.is_none()
    }

    /// The rows drawn last.
    pub fn shown(&self) -> Range<usize> {
        self.shown.clone()
    }

    fn height(&mut self, row: usize, measure: &mut dyn FnMut(usize) -> f32) -> f32 {
        if let Some(height) = self.heights[row] {
            return height;
        }
        let height = measure(row);
        self.heights[row] = Some(height);
        height
    }

    /// The top when the last row ends at the bottom of a view `view` high.
    fn end(&mut self, view: f32, measure: &mut dyn FnMut(usize) -> f32) -> Top {
        let mut row = self.heights.len();
        let mut filled = 0.0;
        while row > 0 && filled < view {
            row -= 1;
            filled += self.height(row, measure);
        }
        Top {
            row,
            offset: filled - view,
        }
    }

    /// How far below the top of `top.row` the end of the rows is, no further than needed to
    /// know that it is `enough`.
    fn below(&mut self, top: Top, enough: f32, measure: &mut dyn FnMut(usize) -> f32) -> f32 {
        let mut below = -top.offset;
        for row in top.row..self.heights.len() {
            if below > enough {
                break;
            }
            below += self.height(row, measure);
        }
        below
    }

    /// Where `row` has to be the top one to be seen, unless it is already.
    fn revealing(
        &mut self,
        row: usize,
        at: Top,
        view: f32,
        measure: &mut dyn FnMut(usize) -> f32,
    ) -> Option<Top> {
        let height = self.height(row, measure);
        if row >= at.row {
            let mut y = -at.offset;
            for above in at.row..row {
                if y > view {
                    break;
                }
                y += self.height(above, measure);
            }
            if y >= 0.0 && y + height <= view {
                return None;
            }
        }
        let offset = if height < view {
            (height - view) / 2.0
        } else {
            0.0
        };
        Some(Top { row, offset })
    }

    /// Scrolls up by `by` in a view `view` high and does what was asked for since; the row
    /// to draw at the top.
    fn place(&mut self, by: f32, view: f32, measure: &mut dyn FnMut(usize) -> f32) -> Top {
        let mut top = match self.top {
            Some(top) => top,
            None => self.end(view, measure),
        };
        if let Some(row) = self.reveal.take().filter(|row| *row < self.heights.len())
            && let Some(there) = self.revealing(row, top, view, measure)
        {
            top = there;
            self.top = Some(top);
        }
        if by == 0.0 && self.top.is_none() {
            return top;
        }
        top.offset -= by;
        while top.offset < 0.0 && top.row > 0 {
            top.row -= 1;
            top.offset += self.height(top.row, measure);
        }
        top.offset = top.offset.max(0.0);
        while top.row + 1 < self.heights.len() {
            let height = self.height(top.row, measure);
            if top.offset < height {
                break;
            }
            top.offset -= height;
            top.row += 1;
        }
        if self.below(top, view, measure) <= view + 0.5 {
            self.top = None;
            return self.end(view, measure);
        }
        self.top = Some(top);
        top
    }

    /// About how much is above the view, and how much there is in all.
    fn extent(&self, top: Top) -> (f32, f32) {
        let known: Vec<f32> = self.heights.iter().flatten().copied().collect();
        let guess = if known.is_empty() {
            GUESS
        } else {
            known.iter().sum::<f32>() / known.len() as f32
        };
        let sum = |rows: &[Option<f32>]| rows.iter().map(|h| h.unwrap_or(guess)).sum::<f32>();
        let above = sum(&self.heights[..top.row]) + top.offset;
        (above.max(0.0), sum(&self.heights))
    }

    /// The top that has about `above` above it.
    fn at(&self, mut above: f32) -> Top {
        let guess = self.extent(Top {
            row: 0,
            offset: 0.0,
        });
        let guess = guess.1 / self.heights.len().max(1) as f32;
        for (row, height) in self.heights.iter().enumerate() {
            let height = height.unwrap_or(guess);
            if above < height {
                return Top { row, offset: above };
            }
            above -= height;
        }
        Top {
            row: self.heights.len().saturating_sub(1),
            offset: 0.0,
        }
    }

    /// Draws the rows in view with `draw`, in all the space there is.
    pub fn show(&mut self, ui: &mut Ui, id: Id, draw: &mut dyn FnMut(&mut Ui, usize)) {
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        let mut ui = ui.new_child(UiBuilder::new().id_salt(id).max_rect(area));
        ui.shrink_clip_rect(area);
        if self.heights.is_empty() {
            self.shown = 0..0;
            return;
        }
        if self.width != area.width() {
            self.width = area.width();
            self.heights.fill(None);
        }

        self.scrollbar_drag(&ui, area, id);
        let by = if ui.rect_contains_pointer(area) {
            ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y))
        } else {
            0.0
        };
        let width = area.width();
        let top = self.place(by, area.height(), &mut |row| {
            measure(&mut ui, vec2(width, f32::INFINITY), &mut |ui| draw(ui, row)).y
        });

        let mut y = area.top() - top.offset;
        let mut row = top.row;
        let mut wrong = false;
        while row < self.heights.len() && y < area.bottom() {
            let height = self.height(row, &mut |row| {
                measure(&mut ui, vec2(width, f32::INFINITY), &mut |ui| draw(ui, row)).y
            });
            let place = Rect::from_min_size(pos2(area.left(), y), vec2(width, height));
            let mut child = ui.new_child(UiBuilder::new().id_salt(row).max_rect(place));
            draw(&mut child, row);
            let drawn = child.min_size().y;
            if (drawn - height).abs() > 0.5 {
                self.heights[row] = Some(drawn);
                wrong = true;
            }
            y += height;
            row += 1;
        }
        self.shown = top.row..row;
        if wrong {
            ui.request_discard("a row of the list changed its height");
        }
        self.scrollbar(&ui, area, id, top);
    }

    /// The scrollbar's handle, if there is more than what is in view.
    fn handle(&self, area: Rect, top: Top) -> Option<Rect> {
        let (above, all) = self.extent(top);
        let view = area.height();
        if all <= view + 1.0 {
            return None;
        }
        let height = (view * view / all).max(BAR_MIN);
        let y = area.top() + (above / (all - view)).min(1.0) * (view - height);
        Some(Rect::from_min_size(
            pos2(area.right() - BAR - 2.0, y),
            vec2(BAR, height),
        ))
    }

    fn scrollbar_drag(&mut self, ui: &Ui, area: Rect, id: Id) {
        let Some(moved) = ui
            .read_response(id.with("bar"))
            .filter(|bar| bar.dragged())
            .map(|bar| bar.drag_delta().y)
            .filter(|moved| *moved != 0.0)
        else {
            return;
        };
        let top = self.top.unwrap_or_else(|| self.at(f32::INFINITY));
        let (_, all) = self.extent(top);
        let Some(handle) = self.handle(area, top) else {
            return;
        };
        let above = match self.top {
            Some(top) => self.extent(top).0,
            None => all - area.height(),
        };
        let way = (area.height() - handle.height()).max(1.0);
        let to = above + moved * (all - area.height()) / way;
        self.top = Some(self.at(to.max(0.0)));
    }

    fn scrollbar(&self, ui: &Ui, area: Rect, id: Id, top: Top) {
        let Some(handle) = self.handle(area, top) else {
            return;
        };
        let bar = ui.interact(
            handle.expand2(vec2(4.0, 0.0)),
            id.with("bar"),
            Sense::drag(),
        );
        let scrolling = ui.rect_contains_pointer(area) || bar.dragged();
        if scrolling {
            let color = if bar.hovered() || bar.dragged() {
                NightPalette::text_secondary()
            } else {
                NightPalette::badge_muted()
            };
            ui.painter()
                .rect_filled(handle, CornerRadius::same(3), color);
        }
    }
}

#[cfg(test)]
mod tests;
