//! The icons for `svg().path(...)`, which draws them in the text color.

use std::{borrow::Cow, cell::RefCell, collections::HashMap};

use gpui::{AssetSource, Result, SharedString};

#[cfg(test)]
mod tests;

thread_local! {
    /// GPUI draws on one thread. The icons by the path they are asked for.
    static ICONS: RefCell<HashMap<&'static str, Installed>> = RefCell::new(HashMap::new());
}

struct Installed {
    svg: String,
    /// GPUI keeps what it drew by this: with every other SVG, it is another one.
    path: SharedString,
    changes: usize,
}

/// Takes the icons: a path like `icons/send.svg` and the SVG of each. Has to run before any
/// is drawn, on the same thread; what is drawn after another call has its icons. One that
/// isn't `good` is as it was.
pub fn install_icons<S: AsRef<str>>(
    icons: impl IntoIterator<Item = (&'static str, S)>,
    good: impl Fn(&str) -> bool,
) {
    ICONS.with_borrow_mut(|installed| {
        for (path, svg) in icons {
            let svg = svg.as_ref();
            let before = installed.get(path);
            if before.is_some_and(|before| before.svg == svg) || !good(svg) {
                continue;
            }
            let changes = before.map_or(0, |before| before.changes + 1);
            let icon = Installed {
                svg: svg.to_owned(),
                path: format!("{path}?{changes}").into(),
                changes,
            };
            installed.insert(path, icon);
        }
    });
}

/// Where [`Icons`] has the icon `path` as it is now.
pub(crate) fn drawn(path: &'static str) -> SharedString {
    let known = ICONS.with_borrow(|icons| icons.get(path).map(|icon| icon.path.clone()));
    known.unwrap_or(path.into())
}

/// Serves the installed icons.
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        // The components ask for theirs by a name, such as `icons/eye-off.svg`
        let name = path.replace('-', "_");
        let svg = ICONS.with_borrow(|icons| {
            let icon = icons.values().find(|icon| icon.path == path);
            let icon = icon.or_else(|| icons.get(name.as_str()));
            icon.map(|icon| icon.svg.clone().into_bytes())
        });
        Ok(svg.map(Cow::Owned))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
