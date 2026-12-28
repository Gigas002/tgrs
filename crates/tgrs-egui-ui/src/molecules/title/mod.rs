//! The title of a panel.

use egui::{Align, FontSelection, Label, Layout, RichText, TextWrapMode, Ui, WidgetText, vec2};

/// Between the lines.
const GAP: f32 = 1.0;

/// `lines` under each other, each cut where it doesn't fit, in the space left but for
/// `indent`. It is one thing for the layout around it, which centers it.
pub fn title(ui: &mut Ui, indent: f32, lines: impl IntoIterator<Item = RichText>) {
    let width = (ui.available_width() - indent).max(0.0);
    let cut = |line: RichText| {
        let wrap = Some(TextWrapMode::Truncate);
        WidgetText::from(line).into_galley(ui, wrap, width, FontSelection::Default)
    };
    let lines: Vec<_> = lines.into_iter().map(cut).collect();
    let text: f32 = lines.iter().map(|line| line.size().y).sum();
    let height = text + GAP * lines.len().saturating_sub(1) as f32;
    let layout = Layout::top_down(Align::Min);
    ui.allocate_ui_with_layout(vec2(width, height), layout, |ui| {
        ui.set_min_size(vec2(width, height));
        ui.spacing_mut().item_spacing.y = GAP;
        for line in lines {
            ui.add(Label::new(line));
        }
    });
}
