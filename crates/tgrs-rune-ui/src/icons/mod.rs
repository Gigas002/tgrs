//! The icons: SVGs drawn in any color.

use std::{cell::RefCell, collections::HashMap};

use rune::{Color, El, OwnedIcon, el};

#[cfg(test)]
mod tests;

thread_local! {
    /// Rune builds what it draws on one thread. With each icon, the SVG it was made of.
    static ICONS: RefCell<HashMap<&'static str, (String, OwnedIcon)>> =
        RefCell::new(HashMap::new());
}

/// Takes the icons: a path like `icons/send.svg` and the SVG of each. Has to run before any
/// is drawn, on the same thread; what is drawn after another call has its icons. One that
/// can't be drawn is as it was.
pub fn install_icons<S: AsRef<str>>(icons: impl IntoIterator<Item = (&'static str, S)>) {
    ICONS.with_borrow_mut(|installed| {
        for (path, svg) in icons {
            let svg = svg.as_ref();
            if installed.get(path).is_some_and(|(before, _)| before == svg) {
                continue;
            }
            // It may be a file of someone else's
            if let Ok(icon) = OwnedIcon::from_restricted_svg(path, svg) {
                installed.insert(path, (svg.to_owned(), icon));
            }
        }
    });
}

/// `path`'s SVG in `color`; an empty square when there is none.
pub fn icon(path: &str, size: f32, color: Color) -> El {
    let icon = ICONS.with_borrow(|icons| icons.get(path).map(|(_, icon)| icon.clone()));
    match icon {
        Some(svg) => rune::icon(svg, size).color(color).a11y_hidden(),
        None => el().size(size, size),
    }
}

/// What a button with only this icon is called for screen readers: `send` for
/// `icons/send.svg`.
pub(crate) fn name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".svg").unwrap_or(file)
}
