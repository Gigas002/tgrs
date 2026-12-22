//! How often the mouse was pressed in a row, counted when it goes down: egui knows a double
//! click only when the button is up again.

use egui::{Context, Id, PointerButton, Pos2};

#[derive(Debug, Clone, Copy, Default)]
struct Presses {
    pass: u64,
    time: f64,
    at: Pos2,
    count: usize,
}

/// 1 for a press of the left button in this frame, 2 for the second of a double click, 0
/// for none.
pub fn presses(ctx: &Context) -> usize {
    let (pressed, time, at) = ctx.input(|i| {
        (
            i.pointer.button_pressed(PointerButton::Primary),
            i.time,
            i.pointer.latest_pos(),
        )
    });
    let (true, Some(at)) = (pressed, at) else {
        return 0;
    };
    let (delay, distance) = ctx.options(|o| {
        let input = &o.input_options;
        (input.max_double_click_delay, input.max_click_dist)
    });
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let last: &mut Presses = data.get_temp_mut_or_default(Id::unique("tgrs-presses"));
        if last.pass != pass || last.count == 0 {
            let again =
                last.count > 0 && time - last.time <= delay && last.at.distance(at) <= distance;
            *last = Presses {
                pass,
                time,
                at,
                count: if again { last.count + 1 } else { 1 },
            };
        }
        last.count
    })
}
