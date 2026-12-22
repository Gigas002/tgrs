//! The right-hand drawer: whatever overlay is open, drawn from the session's generic
//! [`DrawerVm`].

use rune::{El, ScrollSpec, col, el, row};
use tgrs_app::{
    assets::Icon,
    session::{
        Action, Input,
        view_model::drawer::{DrawerRow, DrawerTab, DrawerVm, ProfileHeaderVm},
    },
};
use tgrs_rune_ui::{
    atoms::{
        avatar::{Avatar, Face, avatar},
        button::{ButtonKind, chip, icon_button, text_button},
        label::{line, paragraph, strong, strong_line, strong_paragraph, text},
        text_box::Look,
    },
    molecules::row::{person_row, two_line_row},
    tokens::{NightPalette as P, Size},
};

use crate::app::{TelegramApp, run};

/// Width of the drawer.
pub(crate) const DRAWER: f32 = 340.0;

impl TelegramApp {
    pub(crate) fn drawer(&self) -> Option<El> {
        let mut vm = self.session.drawer_vm()?;
        let title = std::mem::take(&mut vm.title);
        let mut words = col().grow(1.0).shrink().gap(1.0).child(strong_line(
            &*title,
            Size::body(),
            P::text_primary(),
        ));
        if !vm.subtitle.is_empty() {
            let subtitle = std::mem::take(&mut vm.subtitle);
            words = words.child(line(subtitle, Size::small(), P::text_secondary()));
        }
        let close = icon_button(Icon::Close.path(), false);
        let head = row()
            .h(56.0)
            .px(14.0)
            .items_center()
            .child(words)
            .child(close.on_press(run(Action::CloseOverlay)));
        let body = col()
            .key("drawer-body")
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(self.drawer_body(vm).key(title.clone()).padding(Size::md()));
        Some(
            col()
                .key("drawer")
                .w(DRAWER)
                .fill(P::surface())
                .border_sides([0.0, 0.0, 0.0, 1.0], P::border())
                .child(head)
                .child(body),
        )
    }

    fn drawer_body(&self, vm: DrawerVm) -> El {
        let mut body = col().gap(Size::xs());
        if let Some(profile) = vm.profile {
            body = body.child(self.profile_header(profile));
        }
        if !vm.tabs.is_empty() {
            body = body.child(chips(vm.tabs));
        }
        for words in vm.lines {
            body = body.child(paragraph(words, Size::small(), P::text_secondary()));
        }
        if let Some(input) = vm.input {
            body = body.child(self.text_box(Input::Overlay, input.placeholder, Look::Field));
            if !input.hint.is_empty() {
                body = body.child(paragraph(input.hint, Size::small(), P::text_secondary()));
            }
        }
        if let Some(notice) = vm.notice {
            let notice = paragraph(notice, Size::small(), P::text_secondary());
            body = body.child(notice.my(14.0));
        }
        for (i, drawn) in vm.bulk.into_iter().chain(vm.rows).enumerate() {
            body = body.child(drawer_row(drawn).key(format!("row{i}")));
        }
        if !vm.grid.is_empty() {
            let tiles = vm.grid.into_iter().enumerate().map(|(i, tile)| {
                let shown = self
                    .tile(90.0, tile.image.as_deref(), &[&tile.label])
                    .key(i.to_string());
                match tile.action {
                    Some(action) => shown.on_press(run(action)),
                    None => shown,
                }
            });
            body = body.child(row().flex_wrap().gap(5.0).mt(Size::sm()).children(tiles));
        }
        if let Some(footer) = vm.footer {
            let button = text_button(footer.title, ButtonKind::Quiet)
                .key("footer")
                .mt(Size::sm());
            body = body.child(match footer.action {
                Some(action) => button.on_press(run(action)),
                None => button,
            });
        }
        if let Some((heading, members)) = vm.members {
            let line = el().w_full().h(1.0).mt(Size::md()).fill(P::border());
            body = body
                .child(line)
                .child(strong(heading, Size::small(), P::accent_text()));
            for m in members {
                let face = Avatar {
                    face: Face::Text(&m.initials),
                    color: P::peer(m.user_id),
                    online: m.online,
                };
                let person = person_row(face, &m.name, &m.status, m.role.as_deref());
                body = body.child(person.key(m.user_id.to_string()));
            }
        }
        body
    }

    fn profile_header(&self, p: ProfileHeaderVm) -> El {
        let picture = p.avatar.as_deref();
        let picture = picture.and_then(|path| self.picture(path, 72.0));
        let face = Avatar {
            face: match &picture {
                Some(picture) => Face::Picture(picture.pixels()),
                None => Face::Text(&p.initials),
            },
            color: P::peer(p.chat_id),
            online: false,
        };
        let name = strong_paragraph(p.name, Size::heading(), P::text_primary());
        let mut who = col()
            .items_center()
            .gap(Size::xs())
            .child(avatar(face, 72.0))
            .child(name);
        if !p.status.is_empty() {
            who = who.child(paragraph(p.status, Size::small(), P::text_secondary()));
        }
        let mut header = col().gap(Size::xs()).pb(Size::sm()).child(who);
        for (name, value) in p.fields {
            header = header.child(
                col()
                    .gap(1.0)
                    .child(text(name, Size::small(), P::text_secondary()))
                    .child(paragraph(value, Size::small(), P::text_primary())),
            );
        }
        header.child(chips(p.buttons))
    }
}

fn drawer_row(drawn: DrawerRow) -> El {
    let icon = drawn.icon.map(Icon::path);
    let clickable = drawn.action.is_some();
    let shown = two_line_row(icon, &drawn.title, &drawn.subtitle, clickable);
    let shown = match drawn.action {
        Some(action) => shown.on_press(run(action)),
        None => shown,
    };
    match drawn.sides.len() {
        0 => shown,
        1 => row()
            .items_center()
            .child(shown.grow(1.0))
            .child(chips(drawn.sides)),
        // Several don't fit beside the row
        _ => col().child(shown).child(chips(drawn.sides)),
    }
}

fn chips(tabs: Vec<DrawerTab>) -> El {
    let tabs = tabs.into_iter().map(|tab| {
        chip(&*tab.label, tab.active)
            .key(tab.label.to_string())
            .on_press(run(tab.action))
    });
    row().flex_wrap().gap(4.0).children(tabs)
}
