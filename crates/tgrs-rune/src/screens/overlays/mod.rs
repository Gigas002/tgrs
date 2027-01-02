//! The drawer beside the chat: whatever overlay is open, drawn from the session's generic
//! [`DrawerVm`].

use rune::{El, ScrollSpec, col, el, row};
use tgrs_app::{
    session::{
        Action, Input,
        view_model::{
            color_seed,
            drawer::{DrawerRow, DrawerTab, DrawerVm, ProfileHeaderVm},
        },
    },
    theme::panels::{InfoRows, Panel},
};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::{
        avatar::{Avatar, Face, avatar, dot},
        button::{ButtonKind, chip, icon_button, text_button},
        label::{paragraph, strong, strong_paragraph, text, titles},
        text_box::Look,
    },
    molecules::{
        dialog::over_window,
        row::{person_row, two_line_row},
    },
    tokens::{NightPalette as P, Size},
};

use crate::app::{TelegramApp, run};

mod plain;
mod profile;

#[cfg(test)]
mod tests;

impl TelegramApp {
    /// What is open, in `place`.
    pub(super) fn drawer(&self, place: El) -> Option<El> {
        if let Some(profile) = self.session.profile_page_vm() {
            return Some(self.profile_page(profile, place));
        }
        let mut vm = self.session.drawer_vm()?;
        if self.settings.theme.panels.info_rows == InfoRows::Plain {
            return Some(self.plain_drawer(vm, place));
        }
        let title = std::mem::take(&mut vm.title);
        let subtitle = std::mem::take(&mut vm.subtitle);
        let back = vm.back.take();
        let words = titles(&*title, subtitle, P::text_secondary());
        let close = icon_button(Icon::Close.path(), false);
        let mut head = row()
            .h(self.settings.theme.panels.get(Panel::Header).size)
            .px(14.0)
            .gap(Size::xs())
            .items_center();
        if let Some(back_action) = back {
            head = head.child(
                icon_button(Icon::Back.path(), false)
                    .key("drawer-back")
                    .on_press(run(back_action)),
            );
        }
        let head = head
            .child(words)
            .child(close.on_press(run(Action::CloseOverlay)));
        let body = col().key("drawer-body").min_h(0.0);
        // Before that, a box is only as high as what is in it
        let body = if self.session.auth.is_ready() {
            body.grow(1.0)
        } else {
            body.shrink()
        };
        let body = body
            .scroll(ScrollSpec::default())
            .child(self.drawer_body(vm).key(title.clone()).padding(Size::md()));
        Some(place.child(head).child(body))
    }

    /// The active non-profile overlay shown in a centered dimmed modal layer when
    /// `[panels.info] mode = "modal"`, in a window `height` high.
    pub(crate) fn modal_overlay(&self, height: f32) -> Option<El> {
        if !self.session.modal_overlay(&self.settings.theme.panels) {
            return None;
        }
        let card = col()
            .key("modal-card")
            .w(Size::drawer_width())
            .radius(Size::drawer_radius())
            .fill(P::surface())
            .border(1.0, P::drawer_border())
            .shadow(4.0, 24.0, P::bg().alpha(0.6));
        let top = Size::drawer_top();
        let card = match Size::drawer_height() {
            wanted if wanted <= 0.0 => card.max_h(height - 2.0 * top.max(20.0)),
            // The pages of a session keep their height while they change
            wanted if self.session.auth.is_ready() => card.h(wanted),
            wanted => card.max_h(wanted),
        };
        let card = self
            .drawer(card)?
            .modal(true, |app: &mut Self| app.dispatch(Action::CloseOverlay));
        let layer = over_window(card).key("modal-layer");
        Some(if top > 0.0 {
            layer.justify_start().pt(top)
        } else {
            layer
        })
    }

    fn drawer_body(&self, mut vm: DrawerVm) -> El {
        let mut body = col().gap(Size::xs());
        if let Some(profile) = vm.profile.take() {
            body = body.child(self.profile_header(profile));
        }
        body = body.children(self.over_rows(&mut vm));
        let rows = vm.bulk.take().into_iter();
        let rows = rows.chain(std::mem::take(&mut vm.rows)).enumerate();
        body.children(rows.map(|(i, drawn)| drawer_row(drawn).key(format!("row{i}"))))
            .children(self.under_rows(vm))
    }

    /// What is over the rows; it is taken from `vm`.
    fn over_rows(&self, vm: &mut DrawerVm) -> Vec<El> {
        let mut parts = Vec::new();
        if !vm.tabs.is_empty() {
            parts.push(chips(std::mem::take(&mut vm.tabs)));
        }
        parts.extend(vm.qr.take().map(|qr| self.qr_code(Some(&qr))));
        for words in std::mem::take(&mut vm.lines) {
            parts.push(paragraph(words, Size::small(), P::text_secondary()));
        }
        if let Some(input) = vm.input.take() {
            parts.push(self.text_box(Input::Overlay, input.placeholder, Look::Field));
            if !input.hint.is_empty() {
                parts.push(paragraph(input.hint, Size::small(), P::text_secondary()));
            }
        }
        if let Some(notice) = vm.notice.take() {
            let notice = paragraph(notice, Size::small(), P::text_secondary());
            parts.push(notice.my(14.0));
        }
        parts
    }

    /// What is under the rows.
    fn under_rows(&self, vm: DrawerVm) -> Vec<El> {
        let mut parts = Vec::new();
        if !vm.grid.is_empty() {
            let tiles = vm.grid.into_iter().enumerate().map(|(i, tile)| {
                let shown = self
                    .tile(90.0, tile.image.as_deref(), None, &[&tile.label])
                    .key(i.to_string());
                match tile.action {
                    Some(action) => shown.on_press(run(action)),
                    None => shown,
                }
            });
            parts.push(row().flex_wrap().gap(5.0).mt(Size::sm()).children(tiles));
        }
        if let Some(footer) = vm.footer {
            let button = text_button(footer.title, ButtonKind::Quiet)
                .key("footer")
                .mt(Size::sm());
            parts.push(match footer.action {
                Some(action) => button.on_press(run(action)),
                None => button,
            });
        }
        if let Some((heading, members)) = vm.members {
            let line = el().w_full().h(1.0).mt(Size::md()).fill(P::separator());
            parts.push(line);
            parts.push(strong(heading, Size::small(), P::accent_text()));
            for m in members {
                let face = Avatar {
                    face: Face::Text(&m.initials),
                    colors: P::picture(m.user_id),
                    dot: dot(m.online),
                };
                let person = person_row(face, &m.name, &m.status, m.role.as_deref());
                parts.push(person.key(m.user_id.to_string()));
            }
        }
        parts
    }

    /// The picture of a profile, `size` wide.
    pub(super) fn face(&self, p: &ProfileHeaderVm, size: f32) -> El {
        let picture = p.avatar.as_deref();
        let picture = picture.and_then(|path| self.picture(path, size));
        let face = Avatar {
            face: match &picture {
                Some(picture) => Face::Picture(picture.pixels()),
                None => Face::Text(&p.initials),
            },
            colors: P::picture(color_seed(p.chat_id)),
            dot: None,
        };
        avatar(face, size)
    }

    fn profile_header(&self, p: ProfileHeaderVm) -> El {
        let face = self.face(&p, 72.0);
        let name = strong_paragraph(p.name, Size::heading(), P::text_primary());
        let mut who = col().items_center().gap(Size::xs()).child(face).child(name);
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
