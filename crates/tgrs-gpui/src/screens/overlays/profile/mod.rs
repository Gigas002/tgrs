//! A profile in sections (`[panels.info] profile = "sections"`), drawn from the session's
//! [`ProfileVm`].

use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::session::{
    Action,
    view_model::{
        drawer::DrawerRow,
        profile::{CoverButtonVm, FieldVm, MembersVm, ProfileVm},
    },
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::button::qr_button,
    molecules::{
        option_row::{Place, option_divider},
        profile::{
            PICTURE, cover_button, cover_corner, member_row, members_head, profile_cover,
            profile_field, with_button,
        },
    },
};

use super::{face, member_face, plain::option};
use crate::app::{TelegramApp, run};

/// Over and under a divider, and at the ends.
const SKIP: f32 = 7.0;

/// `vm` in `place`.
pub(super) fn page(vm: ProfileVm, place: Div, cx: &Context<TelegramApp>) -> Div {
    let ProfileVm {
        header,
        buttons,
        fields,
        media,
        options,
        members,
    } = vm;
    let close = cover_corner("drawer-close", Icon::Close.path());
    let buttons = buttons.into_iter().enumerate();
    let buttons = buttons.map(|(i, vm): (usize, CoverButtonVm)| {
        let button = cover_button(("profile-btn", i), vm.icon.path(), vm.label);
        button.on_click(run(vm.action, cx))
    });
    let id = SharedString::from(format!("profile {}", header.chat_id));
    let picture = face(&header, PICTURE);
    let cover = profile_cover(
        picture,
        header.name,
        header.status,
        buttons.collect(),
        close.on_click(run(Action::CloseOverlay, cx)),
    );
    let rows = |id, rows: Vec<DrawerRow>| {
        let rows = rows.into_iter().enumerate();
        let rows = rows.map(|(i, row)| option((id, i), row, Place::PROFILE, cx));
        rows.collect::<Vec<_>>()
    };
    let fields = fields.into_iter().enumerate();
    let sections = [
        fields.map(|(i, vm)| field(i, vm, cx)).collect(),
        rows("profile-media", media),
        rows("profile-option", options),
        members.map(people).unwrap_or_default(),
    ];
    let sections = sections.into_iter().filter(|section| !section.is_empty());
    let sections = sections.enumerate().flat_map(|(at, section)| {
        // The cover ends where the first begins
        let divider = (at > 0).then(option_divider);
        let section = div().w_full().py(px(SKIP)).children(section);
        divider.into_iter().chain([section])
    });
    let shown = div().w_full().child(cover).children(sections);
    let body = div().id(id).size_full().overflow_y_scrollbar();
    place.child(body.child(shown))
}

fn field(at: usize, vm: FieldVm, cx: &Context<TelegramApp>) -> AnyElement {
    let id = ("profile-field", at);
    let shown = profile_field(id, vm.value, vm.label, vm.action.is_some());
    let shown = match vm.action {
        Some(action) => shown.on_click(run(action, cx)),
        None => shown,
    };
    let Some(qr) = vm.qr else {
        return shown.into_any_element();
    };
    let button = qr_button("profile-qr", Icon::QrCode.path());
    with_button(shown, button.on_click(run(qr, cx))).into_any_element()
}

/// The members under how many there are.
fn people(vm: MembersVm) -> Vec<AnyElement> {
    let head = members_head(vm.icon.path(), vm.count);
    let shown = vm.shown.into_iter().map(|member| {
        let face = member_face(&member);
        member_row(face, member.name, member.status, member.role).into_any_element()
    });
    [head.into_any_element()].into_iter().chain(shown).collect()
}
