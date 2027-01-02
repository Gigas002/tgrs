//! A profile in sections (`[panels.info] profile = "sections"`), drawn from the session's
//! [`ProfileVm`].

use rune::{El, ScrollSpec, col};
use tgrs_app::session::{
    Action,
    view_model::{
        drawer::{DrawerRow, MemberVm},
        profile::{CoverButtonVm, FieldVm, ProfileVm},
    },
};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::avatar::{Avatar, Face, dot},
    molecules::{
        option_row::{Place, option_divider},
        profile::{
            PICTURE, cover_button, cover_corner, member_row, members_head, profile_cover,
            profile_field, qr_button, with_button,
        },
    },
    tokens::NightPalette as P,
};

use super::plain::option;
use crate::app::{TelegramApp, run};

/// Over and under a divider, and at the ends.
const SKIP: f32 = 7.0;

impl TelegramApp {
    /// `vm` in `place`.
    pub(super) fn profile_page(&self, vm: ProfileVm, place: El) -> El {
        let ProfileVm {
            header,
            buttons,
            fields,
            media,
            options,
            members,
        } = vm;
        let close = cover_corner(Icon::Close.path())
            .key("drawer-close")
            .on_press(run(Action::CloseOverlay));
        let cover = profile_cover(
            self.face(&header, PICTURE),
            &header.name,
            &header.status,
            buttons.into_iter().map(button),
            close,
        );
        let rows = |rows: Vec<DrawerRow>| {
            let rows = rows.into_iter();
            rows.map(|row| option(row, Place::PROFILE)).collect()
        };
        let members = members.map(|members| {
            let head = members_head(members.icon.path(), &members.count);
            let shown = members.shown.iter().map(member);
            [head].into_iter().chain(shown).collect()
        });
        let sections: [Vec<El>; 4] = [
            fields.into_iter().map(field).collect(),
            rows(media),
            rows(options),
            members.unwrap_or_default(),
        ];
        let sections = sections.into_iter().filter(|section| !section.is_empty());
        let sections = sections.enumerate().flat_map(|(at, section)| {
            // The cover ends where the first begins
            let divider = (at > 0).then(|| option_divider().key(format!("over section {at}")));
            let section = col()
                .key(format!("section {at}"))
                .w_full()
                .shrink_by(0.0)
                .py(SKIP)
                .children(section);
            divider.into_iter().chain([section])
        });
        let body = col().key("drawer-body").w_full().grow(1.0).min_h(0.0);
        let shown = col()
            .key(format!("profile {}", header.chat_id))
            .w_full()
            .shrink_by(0.0)
            .child(cover)
            .children(sections);
        place.child(body.scroll(ScrollSpec::default()).child(shown))
    }
}

fn button(vm: CoverButtonVm) -> El {
    cover_button(vm.icon.path(), &vm.label)
        .key(vm.icon.path())
        .on_press(run(vm.action))
}

fn field(vm: FieldVm) -> El {
    let shown = profile_field(&vm.value, &vm.label, vm.action.is_some());
    let shown = match vm.action {
        Some(action) => shown.on_press(run(action)),
        None => shown,
    };
    let Some(qr_action) = vm.qr else {
        return shown;
    };
    let qr = qr_button(Icon::QrCode.path()).key("profile-qr");
    with_button(shown, qr.on_press(run(qr_action)))
}

fn member(member: &MemberVm) -> El {
    let face = Avatar {
        face: Face::Text(&member.initials),
        colors: P::picture(member.user_id),
        dot: dot(member.online),
    };
    member_row(face, &member.name, &member.status, member.role.as_deref())
        .key(member.user_id.to_string())
}
