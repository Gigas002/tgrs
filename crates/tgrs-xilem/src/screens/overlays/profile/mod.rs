//! A profile in sections (`[panels.info] profile = "sections"`), drawn from the session's
//! [`ProfileVm`].

use tgrs_app::session::{
    Action,
    view_model::{
        drawer::DrawerRow,
        profile::{CoverButtonVm, FieldVm, MembersVm, ProfileVm},
    },
};
use tgrs_assets::Icon;
use tgrs_xilem_ui::{
    atoms::{button::qr_button, scrolled::scrolled},
    molecules::{
        option_row::{Place, option_divider},
        profile::{
            PICTURE, cover_button, cover_corner, member_row, members_head, profile_cover,
            profile_field,
        },
    },
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{layout::Length, properties::Padding},
    style::Style,
    view::sized_box,
};

use super::{Any, act, face, list, member_face, plain::option};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// Over and under a divider, and at the ends.
const SKIP: f64 = 7.0;

/// `vm` in all the space there is.
pub(super) fn page(state: &mut AppState, vm: ProfileVm, theme: Theme) -> Any {
    let ProfileVm {
        header,
        buttons,
        fields,
        media,
        options,
        members,
    } = vm;
    let button =
        |vm: CoverButtonVm| cover_button(vm.icon.path(), &vm.label, theme, act(vm.action)).boxed();
    let close = cover_corner(Icon::Close.path(), theme, act(Action::CloseOverlay));
    let buttons = buttons.into_iter().map(button);
    let picture = face(state, &header, PICTURE, theme);
    let words = [&*header.name, &*header.status];
    let cover = profile_cover(picture, words, buttons.collect(), close, theme);
    let rows = |rows: Vec<DrawerRow>| {
        let rows = rows.into_iter();
        rows.map(|row| option(row, Place::PROFILE, theme)).collect()
    };
    let sections: [Vec<Any>; 4] = [
        fields.into_iter().map(|vm| field(vm, theme)).collect(),
        rows(media),
        rows(options),
        members.map(|vm| people(vm, theme)).unwrap_or_default(),
    ];
    let mut shown = vec![cover.boxed()];
    let sections = sections.into_iter().filter(|section| !section.is_empty());
    for (at, section) in sections.enumerate() {
        // The cover ends where the first begins
        if at > 0 {
            shown.push(option_divider(theme).boxed());
        }
        let section = sized_box(list(0.0, section));
        shown.push(section.padding(Padding::vertical(Length::px(SKIP))).boxed());
    }
    scrolled(list(0.0, shown)).boxed()
}

fn field(vm: FieldVm, theme: Theme) -> Any {
    let qr = vm.qr;
    let qr = qr.map(|action| qr_button(Icon::QrCode.path(), theme, act(action)));
    profile_field([&vm.value, &vm.label], qr, theme, vm.action.map(act))
}

/// The members under how many there are.
fn people(vm: MembersVm, theme: Theme) -> Vec<Any> {
    let head = members_head(vm.icon.path(), &vm.count, theme);
    let shown = vm.shown.into_iter().map(|member| {
        let face = member_face(&member, theme);
        let words = [&*member.name, &*member.status];
        member_row(face, words, member.role.as_deref(), theme).boxed()
    });
    [head.boxed()].into_iter().chain(shown).collect()
}
