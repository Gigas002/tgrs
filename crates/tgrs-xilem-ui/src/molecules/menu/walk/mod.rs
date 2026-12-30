//! The way through a menu with the keys and the pointer.

use xilem::masonry::core::keyboard::{Key as Pressed, KeyState, KeyboardEvent, NamedKey};

#[cfg(test)]
mod tests;

/// What a key does in an open menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Key {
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

impl Key {
    /// What `event` does, if anything.
    pub fn of(event: &KeyboardEvent) -> Option<Self> {
        let held = event.modifiers;
        if event.state != KeyState::Down || held.ctrl() || held.alt() || held.meta() {
            return None;
        }
        let shift = held.shift();
        Some(match &event.key {
            Pressed::Named(NamedKey::Tab) if shift => Self::Up,
            _ if shift => return None,
            Pressed::Named(key) => match key {
                NamedKey::ArrowUp => Self::Up,
                NamedKey::ArrowDown | NamedKey::Tab => Self::Down,
                NamedKey::Home => Self::First,
                NamedKey::End => Self::Last,
                NamedKey::ArrowRight => Self::In,
                NamedKey::ArrowLeft => Self::Out,
                NamedKey::Enter => Self::Do,
                NamedKey::Escape => Self::Close,
                _ => return None,
            },
            Pressed::Character(text) if text == " " => Self::Do,
            Pressed::Character(_) => return None,
        })
    }
}

/// What to do after a [`Key`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum After {
    /// Draw where [`Walk`] is now.
    Draw,
    /// Do what the reached entry says.
    Do,
    /// Close the menu.
    Close,
}

/// Where somebody is in a menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Walk {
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
