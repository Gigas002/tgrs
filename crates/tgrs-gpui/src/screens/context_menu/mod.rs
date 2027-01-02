//! The menu of a chat or a message at the pointer, drawn from the session's
//! [`MenuVm`], with the reactions above it.

use std::{cell::Cell, rc::Rc};

use gpui::{
    Anchor, AnyElement, Bounds, Context, Div, Edges, FocusHandle, MouseButton, MouseDownEvent,
    Pixels, Point, Stateful, Window, anchored, canvas, deferred, div, point, prelude::*, px,
};
use tgrs_app::session::{
    Action, Menu,
    view_model::menu::{MenuItem, MenuVm},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::molecules::{
    menu::{
        After, Key, MENU, MenuEntry, Walk, menu, menu_entry, menu_line, menu_reaction,
        menu_reactions,
    },
    reaction_strip::{emoji_tile, menu_corner, more_tile, over_menu},
};
use tgrs_i18n::t;

use super::window::beside_shadows;
use crate::app::TelegramApp;

/// Between a menu and what it is at.
const GAP: f32 = 2.0;
/// Between a menu and the edges of the window.
const MARGIN: f32 = 8.0;

/// Where something was drawn the last time.
pub(crate) type Seen = Rc<Cell<Bounds<Pixels>>>;

/// The open menu.
pub(crate) struct OpenMenu {
    /// What it is at: the pointer or a button.
    at: Bounds<Pixels>,
    /// It has the focus while it is open.
    focus: FocusHandle,
    /// What had it before.
    before: Option<FocusHandle>,
    walk: Walk,
    /// The entries, and the menu that one of them has opened.
    entries: Vec<Seen>,
    beside: Seen,
}

/// Remembers in `seen` where the element that this is put in is drawn; the element has to be
/// what its place is relative to.
pub(crate) fn watch(seen: &Seen) -> impl IntoElement {
    let seen = seen.clone();
    let watch = move |bounds, _: &mut Window, _: &mut gpui::App| seen.set(bounds);
    canvas(watch, |_, (), _, _| {}).absolute().inset_0()
}

impl TelegramApp {
    /// Opens the menu of a chat or a message at the pointer.
    pub(crate) fn open_menu(
        &mut self,
        menu: Menu,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = Bounds {
            origin: position,
            ..Bounds::default()
        };
        self.open_menu_at(menu, at, window, cx);
    }

    /// Opens a menu under what is `at` this place.
    pub(crate) fn open_menu_at(
        &mut self,
        menu: Menu,
        at: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // One that was open gives back what it took
        let before = match self.menu.take() {
            Some(open) => open.before,
            None => window.focused(cx),
        };
        self.dispatch(Action::OpenMenu(menu), cx);
        let Some(vm) = self.session.menu_vm() else {
            return;
        };
        let focus = cx.focus_handle();
        // After the click, which would give the focus to what was clicked
        let handle = focus.clone();
        window.defer(cx, move |window, cx| window.focus(&handle, cx));
        self.menu = Some(OpenMenu {
            at,
            focus,
            before,
            walk: Walk::default(),
            entries: vm.items.iter().map(|_| Seen::default()).collect(),
            beside: Seen::default(),
        });
    }

    /// Does `action` of the open menu, which has done its work then, unless it is to be
    /// confirmed.
    fn choose(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.menu.as_ref().and_then(|open| open.before.clone());
        self.dispatch(action, cx);
        if self.menu.is_none()
            && let Some(before) = before
        {
            window.focus(&before, cx);
        }
    }

    fn menu_key(&mut self, key: &Key, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vm) = self.session.menu_vm() else {
            return;
        };
        let menus: Vec<_> = vm.items.iter().map(|item| item.submenu.len()).collect();
        let Some(open) = &mut self.menu else {
            return;
        };
        match open.walk.follow(*key, &menus) {
            After::Draw => cx.notify(),
            After::Close => self.choose(Action::CloseMenu, window, cx),
            After::Do => {
                if let Some(item) = reached(&vm, open.walk) {
                    self.choose(item.action.clone(), window, cx);
                }
            }
        }
    }

    pub(crate) fn render_context_menu(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let vm = self.session.menu_vm()?;
        let open = self.menu.as_ref()?;
        let walk = open.walk;
        let beside = walk.entry.filter(|_| walk.open);
        let submenu = beside.and_then(|at| {
            let items = vm.items.get(at)?.submenu.iter().enumerate();
            let entries = items.map(|(i, item)| {
                let pointed = move |walk: &mut Walk| walk.beside = Some(i);
                let shown = entry(("sub-entry", i), item, walk.beside == Some(i));
                let shown = self.menu_item(shown, item, pointed, cx);
                shown.into_any_element()
            });
            let submenu = menu("submenu", entries).child(watch(&open.beside));
            Some(beside_entry(open.entries.get(at)?.get(), submenu, window))
        });
        let strip = vm.more_reactions.as_ref().map(|more| {
            let reactions = vm.reactions.iter().enumerate();
            let tiles = reactions.map(|(i, (emoji, action))| {
                Self::menu_choice(emoji_tile(("reaction", i), emoji), action, cx)
            });
            let says = t!("menu-more-reactions");
            let arrow = more_tile("more-reactions", Icon::ExpandLight.path(), says);
            let arrow = Self::menu_choice(arrow, more, cx);
            tiles.chain([arrow]).collect::<Vec<_>>()
        });
        let inside = strip.is_none() && !vm.reactions.is_empty();
        let reactions = inside.then(|| {
            let reactions = vm.reactions.iter().enumerate();
            menu_reactions(reactions.map(|(i, (emoji, action))| {
                Self::menu_choice(menu_reaction(("reaction", i), emoji), action, cx)
            }))
        });
        let entries = vm.items.iter().enumerate().flat_map(|(i, item)| {
            let opens = !item.submenu.is_empty();
            let shown = entry(("entry", i), item, walk.entry == Some(i));
            let pointed = move |walk: &mut Walk| walk.point_at(i, opens);
            let shown = self.menu_item(shown, item, pointed, cx);
            let watched = open.entries.get(i).filter(|_| opens).map(watch);
            let line = item.divided.then(|| menu_line().into_any_element());
            let shown = shown.children(watched).into_any_element();
            line.into_iter().chain([shown])
        });
        let reactions = reactions.map(IntoElement::into_any_element);
        let entries: Vec<_> = reactions.into_iter().chain(entries).collect();
        let aside = open.beside.clone();
        let shown = menu("menu", entries);
        let (shown, corner) = match strip {
            Some(tiles) => (over_menu(shown, tiles), menu_corner()),
            None => (shown, Point::default()),
        };
        let shown = shown
            .track_focus(&open.focus)
            .key_context(MENU)
            .on_action(cx.listener(Self::menu_key))
            // The one beside it is a part of it
            .on_mouse_down_out(cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                let own = this.menu.as_ref().is_some_and(|open| open.walk.open);
                if !(own && aside.get().contains(&ev.position)) {
                    this.choose(Action::CloseMenu, window, cx);
                }
            }));
        let (shadows, margin) = beside_shadows(px(MARGIN), window);
        let place = anchored()
            .anchor(Anchor::TopLeft)
            .attach(open.at, Anchor::BottomLeft)
            .offset(point(-corner.x - shadows.left, px(GAP) - corner.y))
            .snap_to_window_with_margin(Edges {
                left: margin,
                right: margin,
                ..Edges::all(px(MARGIN))
            });
        let shown = div().pl(shadows.left).pr(shadows.right).child(shown);
        let both = div().child(place.child(shown)).children(submenu);
        Some(deferred(both).priority(3).into_any_element())
    }

    /// `shown`, which does this `action` of the open menu.
    fn menu_choice(shown: Stateful<Div>, action: &Action, cx: &Context<Self>) -> Stateful<Div> {
        let action = action.clone();
        shown.on_click(cx.listener(move |this, _, window, cx| {
            this.choose(action.clone(), window, cx);
        }))
    }

    /// `shown`, which does what `item` says; `pointed` says where the pointer is over it.
    fn menu_item(
        &self,
        shown: Stateful<Div>,
        item: &MenuItem,
        pointed: impl Fn(&mut Walk) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let action = item.submenu.is_empty().then(|| item.action.clone());
        shown
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                let Some(open) = &mut this.menu else {
                    return;
                };
                let before = open.walk;
                pointed(&mut open.walk);
                if open.walk != before {
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(action) = action.clone() {
                    this.choose(action, window, cx);
                }
            }))
    }
}

/// `submenu` beside its entry, on the side where there is space.
fn beside_entry(entry: Bounds<Pixels>, submenu: Stateful<Div>, window: &Window) -> AnyElement {
    let (shadows, margin) = beside_shadows(px(MARGIN), window);
    let place = anchored()
        .anchor(Anchor::TopLeft)
        .attach(entry, Anchor::TopRight)
        .offset(point(px(0.0), -shadows.top))
        .snap_to_window_with_margin(Edges {
            top: margin,
            bottom: margin,
            ..Edges::all(px(MARGIN))
        });
    let submenu = div().pt(shadows.top).pb(shadows.bottom).child(submenu);
    // Over the menu, where there is little of it
    deferred(place.child(submenu))
        .priority(4)
        .into_any_element()
}

/// The entry that somebody is at in `vm`.
fn reached(vm: &MenuVm, walk: Walk) -> Option<&MenuItem> {
    let entry = vm.items.get(walk.entry?)?;
    match walk.beside {
        Some(at) => entry.submenu.get(at),
        None => Some(entry),
    }
}

fn entry(id: (&'static str, usize), item: &MenuItem, reached: bool) -> Stateful<Div> {
    let entry = MenuEntry {
        icon: item.icon.map(Icon::path),
        label: item.label.clone().into(),
        danger: item.danger,
        arrow: (!item.submenu.is_empty()).then(|| Icon::Submenu.path()),
        reached,
    };
    menu_entry(id, entry)
}

#[cfg(test)]
mod tests;
