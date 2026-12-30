//! Icons: SVGs drawn in one color.

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use xilem::{Color, WidgetView, masonry::kurbo::Size};

mod drawing;

pub use drawing::{Drawing, DrawingWidget, drawing};

thread_local! {
    /// Xilem builds what it draws on one thread.
    static ICONS: RefCell<Installed> = RefCell::default();
}

/// The icons there are.
#[derive(Default)]
struct Installed {
    /// The SVG of each path.
    svgs: HashMap<&'static str, String>,
    /// Those that were drawn, by their path and their color.
    drawings: HashMap<(&'static str, [u8; 4]), Arc<Drawing>>,
}

/// Takes the icons: a path like `icons/send.svg` and the SVG of each. Has to run before any
/// is drawn, on the same thread; what is drawn after another call has its icons. One that
/// can't be read is as it was.
pub fn install_icons<S: AsRef<str>>(icons: impl IntoIterator<Item = (&'static str, S)>) {
    ICONS.with_borrow_mut(|installed| {
        for (path, svg) in icons {
            let svg = svg.as_ref();
            let same = installed.svgs.get(path).is_some_and(|before| before == svg);
            if same || Drawing::parse(svg).is_none() {
                continue;
            }
            installed.svgs.insert(path, svg.to_owned());
            installed.drawings.retain(|(of, _), _| *of != path);
        }
    });
}

/// The icons the design system draws by itself, by their paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icons {
    /// Navigates back inside a panel.
    pub back: &'static str,
    /// Closes a panel.
    pub close: &'static str,
    /// Before a link.
    pub link: &'static str,
    /// On a pinned chat.
    pub pin: &'static str,
    /// Opens a message's actions.
    pub more: &'static str,
    /// A selected message, or a sent receipt.
    pub check: &'static str,
    /// A read receipt.
    pub check_double: &'static str,
    /// A custom-emoji reaction badge.
    pub star: &'static str,
    /// A message that can be selected.
    pub circle: &'static str,
}

/// The icon at `path`, read once per color; nothing when there is none.
pub fn colored(path: &'static str, color: Color) -> Arc<Drawing> {
    let rgba = color.to_rgba8();
    ICONS.with_borrow_mut(|installed| {
        let Installed { svgs, drawings } = installed;
        let drawing = drawings
            .entry((path, rgba.to_u8_array()))
            .or_insert_with(|| {
                let hex = format!("#{:02x}{:02x}{:02x}", rgba.r, rgba.g, rgba.b);
                let svg = svgs.get(path).map(|svg| svg.replace("currentColor", &hex));
                let drawing = svg.and_then(|svg| Drawing::parse(&svg));
                drawing.unwrap_or_default().into()
            });
        Arc::clone(drawing)
    })
}

/// The icon at `path` in `color`.
pub fn svg_icon<State: 'static>(
    path: &'static str,
    color: Color,
    size_px: f64,
) -> impl WidgetView<State> + use<State> {
    drawing(colored(path, color), None, Size::new(size_px, size_px))
}

#[cfg(test)]
mod tests;
