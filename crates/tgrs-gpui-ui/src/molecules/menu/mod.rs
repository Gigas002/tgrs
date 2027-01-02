//! The parts of a menu, and the way through it with the keys and the pointer.

use gpui::{
    AnyElement, BoxShadow, Div, ElementId, KeyBinding, Role, SharedString, Stateful, div, point,
    prelude::*, px,
};

use crate::{
    atoms::{button::icon, frame::frame, label::text, ripple::ripple},
    tokens::{Control, NightPalette as P, Outlined, Size, Typeface, faded},
};

#[cfg(test)]
mod tests;

/// The key context of an open menu, which has the focus.
pub const MENU: &str = "Menu";
/// From the arrow of an entry to the right end of the entry.
const ARROW_RIGHT: f32 = 6.0;
/// Between the reactions and the sides of a menu.
const REACTIONS: f32 = 6.0;
/// Width of a reaction to pick.
const REACTION: f32 = 30.0;

/// What a key does in an open menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug, gpui::Action)]
#[action(namespace = tgrs_menu, no_json)]
pub enum Key {
    /// To the entry over it.
    Up,
    /// To the entry under it.
    Down,
    /// To the first entry.
    First,
    /// To the last one.
    Last,
    /// Into the menu that the entry opens.
    In,
    /// Back out of it.
    Out,
    /// Does what the entry says.
    Do,
    /// Closes the menu, or the one beside it.
    Close,
}

/// The keys of a menu.
pub fn keys() -> impl Iterator<Item = KeyBinding> {
    const KEYS: [(&str, Key); 11] = [
        ("up", Key::Up),
        ("shift-tab", Key::Up),
        ("down", Key::Down),
        ("tab", Key::Down),
        ("home", Key::First),
        ("end", Key::Last),
        ("right", Key::In),
        ("left", Key::Out),
        ("enter", Key::Do),
        ("space", Key::Do),
        ("escape", Key::Close),
    ];
    let bind = |(chord, key)| KeyBinding::new(chord, key, Some(MENU));
    KEYS.into_iter().map(bind)
}

/// What to do after a [`Key`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    /// Draw where [`Walk`] is now.
    Draw,
    /// Do what the reached entry says.
    Do,
    /// Close the menu.
    Close,
}

/// Where somebody is in a menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Walk {
    /// The entry that is reached, with the keys or the pointer.
    pub entry: Option<usize>,
    /// Whether the menu of that entry is open beside it.
    pub open: bool,
    /// The entry that is reached in it.
    pub beside: Option<usize>,
}

impl Walk {
    /// The pointer is over `entry`, whose own menu opens if it `has_menu`.
    pub const fn point_at(&mut self, entry: usize, has_menu: bool) {
        *self = Self {
            entry: Some(entry),
            open: has_menu,
            beside: None,
        };
    }

    /// Follows `key` in a menu whose entries have that many entries in the menus of their own.
    pub fn follow(&mut self, key: Key, menus: &[usize]) -> After {
        let own = self.entry.and_then(|at| menus.get(at)).copied();
        let own = own.unwrap_or_default();
        let inside = self.open && self.beside.is_some();
        match key {
            Key::Close if !inside => return After::Close,
            Key::Do if inside => return After::Do,
            Key::Do if self.entry.is_some() && own == 0 => return After::Do,
            Key::Do | Key::In if own > 0 && !inside => {
                self.open = true;
                self.beside = Some(0);
            }
            Key::Do | Key::In => {}
            Key::Close | Key::Out => {
                self.open = false;
                self.beside = None;
            }
            _ if inside => self.beside = moved(self.beside, key, own),
            _ => {
                *self = Self {
                    entry: moved(self.entry, key, menus.len()),
                    ..Self::default()
                };
            }
        }
        After::Draw
    }
}

/// Where `key` leads from `at` in a list of `count`, whose ends meet.
fn moved(at: Option<usize>, key: Key, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (key, at) {
        (Key::Down, Some(at)) if at < last => at + 1,
        (Key::Up, Some(at)) if at > 0 => at - 1,
        (Key::Up | Key::Last, _) => last,
        _ => 0,
    })
}

/// A menu with `entries`.
pub fn menu(
    id: impl Into<ElementId>,
    entries: impl IntoIterator<Item = AnyElement>,
) -> Stateful<Div> {
    let style = Control::Menu.style();
    let radius = style.radius.unwrap_or(px(10.0));
    let shadow = BoxShadow {
        color: faded(P::bg(), 0.5).into(),
        offset: point(px(0.0), px(4.0)),
        blur_radius: px(16.0),
        spread_radius: px(0.0),
        inset: false,
    };
    div()
        .id(id)
        .role(Role::Menu)
        .occlude()
        .flex()
        .flex_col()
        .min_w(Size::menu_min_width())
        .px(Size::menu_padding_x())
        .py(Size::menu_padding_y())
        .rounded(radius)
        .bg(style.background.unwrap_or_else(P::surface))
        .shadow(vec![shadow])
        .children(entries)
        .child(frame(radius, P::popover_border()).outlined(&style))
}

/// What an entry of a menu says.
#[derive(Debug, Clone, Default)]
pub struct MenuEntry {
    /// The SVG before it.
    pub icon: Option<&'static str>,
    /// Its text.
    pub label: SharedString,
    /// It destroys something.
    pub danger: bool,
    /// The arrow of an entry that opens a menu of its own.
    pub arrow: Option<&'static str>,
    /// The pointer or the keys have reached it.
    pub reached: bool,
}

/// An entry of a menu, as wide as the menu; what a click does is the caller's.
pub fn menu_entry(id: impl Into<ElementId>, entry: MenuEntry) -> Stateful<Div> {
    let style = Control::Menu.style();
    let color = if entry.danger {
        P::danger()
    } else {
        style.foreground.unwrap_or_else(P::text_primary)
    };
    let own = Some(P::menu_icon()).filter(|own| own.a > 0.0 && !entry.danger);
    let size = Size::menu_icon_size();
    let drawn = |path| icon(path, size.into(), own.unwrap_or(color));
    let [x, y] = style.padding.unwrap_or([px(12.0), px(6.0)]);
    let arrow = entry.arrow.map(|path| {
        let arrow = icon(path, size.into(), own.unwrap_or_else(P::text_secondary));
        let place = div().absolute().top_0().bottom_0().right(px(ARROW_RIGHT));
        place.flex().items_center().child(arrow)
    });
    let hovered = style.hover.unwrap_or_else(P::surface_elevated);
    div()
        .id(id)
        .role(Role::MenuItem)
        .aria_label(entry.label.clone())
        .cursor_pointer()
        .relative()
        .flex()
        .items_center()
        .gap(Size::menu_icon_gap())
        .px(x)
        .py(y)
        .when(arrow.is_some(), |shown| {
            shown.pr(x + size + px(ARROW_RIGHT))
        })
        .rounded(Size::menu_entry_radius())
        .when(entry.reached, |shown| shown.bg(hovered))
        .children(ripple(P::menu_ripple(), Size::menu_entry_radius()))
        .children(entry.icon.map(drawn))
        .child(text(entry.label, Typeface::button(), color))
        .children(arrow)
}

/// The line between two entries of a menu.
pub fn menu_line() -> Div {
    let line = div().w_full().flex_none().h(Size::menu_line());
    line.my(Size::menu_line_gap()).bg(P::separator())
}

/// A line of `reactions` over the entries of a menu, with a line under it.
pub fn menu_reactions(reactions: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    // They stay off the sides where the entries reach them
    let inset = (px(REACTIONS) - Size::menu_padding_x()).max(px(0.0));
    let line = div().w_full().h(px(1.0)).my(px(4.0)).bg(P::separator());
    let reactions = div().flex().gap(px(4.0)).px(inset).children(reactions);
    div().flex().flex_col().child(reactions).child(line)
}

/// An emoji to pick.
pub fn menu_reaction(id: impl Into<ElementId>, emoji: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(emoji)
        .size(px(REACTION))
        .rounded(Size::radius())
        .cursor_pointer()
        .hover(|shown| shown.bg(P::surface_elevated()))
        .flex()
        .items_center()
        .justify_center()
        .child(text(emoji, px(REACTION * 0.55), P::text_primary()))
}
