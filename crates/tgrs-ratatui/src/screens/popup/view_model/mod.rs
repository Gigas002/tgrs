//! What the popup shows: the shared overlay or menu as text, a text box, tabs and one list
//! of entries, each with the keys that run it.

use crossterm::event::{KeyCode, KeyModifiers};
use tgrs_app::{
    qr::Qr,
    session::{
        Action as SessionAction, Menu, MessageOp, Open, Session,
        overlay::Overlay,
        view_model::{
            drawer::{DrawerInput, DrawerRow, DrawerTab, DrawerVm},
            menu::MenuVm,
        },
    },
};
use tgrs_assets::Icon;
use tgrs_i18n::t;

use crate::{
    app::{
        action::{Action, MessageCommand, PopupOp},
        event::Event,
    },
    settings::{ActionBinding, Keymap},
    ui::component_name::ComponentName,
};

/// Something to pick.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    /// Drawn before the label: a checkbox, the state of a download.
    pub icon: Option<Icon>,
    /// What it says.
    pub label: String,
    /// More about it; may be empty.
    pub detail: String,
    /// What picking it does; `None`: it only tells something.
    pub action: Option<Action>,
    /// What else it offers, with the key of each.
    pub sides: Vec<DrawerTab>,
    /// The keys of `sides`, as bound in this popup.
    pub side_keys: Vec<String>,
    /// The keys that run it without moving to it.
    pub keys: Vec<Event>,
    /// It is what is chosen now, or it's yours.
    pub active: bool,
    /// It deletes or leaves.
    pub danger: bool,
    /// It waits to be confirmed.
    pub armed: bool,
    /// It is done to the whole list.
    pub bulk: bool,
    /// A heading shown above it; may be empty.
    pub heading: String,
}

/// The popup, without what is highlighted in it.
#[derive(Debug, Clone, Default)]
pub struct PopupVm {
    /// The title on the frame.
    pub title: String,
    /// A line under the title; may be empty.
    pub subtitle: String,
    /// Label and value of each profile field.
    pub fields: Vec<(String, String)>,
    /// The lines of a QR code.
    pub code: Vec<String>,
    /// Lines of text.
    pub lines: Vec<String>,
    /// The tabs, or the fields to edit.
    pub tabs: Vec<DrawerTab>,
    /// The text box.
    pub input: Option<DrawerInput>,
    /// `Loading…`, `Nothing found`.
    pub notice: Option<String>,
    /// What can be picked.
    pub entries: Vec<Entry>,
}

impl PopupVm {
    /// The entry highlighted first: what waits to be confirmed, or the first of the list,
    /// after what is done to all of it.
    pub fn first(&self) -> usize {
        let usable = |entry: &Entry| entry.action.is_some();
        self.entries
            .iter()
            .position(|entry| entry.armed)
            .or_else(|| {
                self.entries
                    .iter()
                    .position(|entry| usable(entry) && !entry.bulk)
            })
            .or_else(|| self.entries.iter().position(usable))
            .unwrap_or(0)
    }

    /// The entry after or before `from`, stopping at the ends.
    pub fn step(&self, from: usize, forward: bool) -> usize {
        if forward {
            (from + 1).min(self.entries.len().saturating_sub(1))
        } else {
            from.saturating_sub(1)
        }
    }

    /// What shows the tab after or before the shown one, going around.
    pub fn stepped_tab(&self, forward: bool) -> Option<SessionAction> {
        let len = self.tabs.len();
        let shown = self.tabs.iter().position(|tab| tab.active)?;
        let next = if forward { shown + 1 } else { shown + len - 1 } % len;
        Some(self.tabs[next].action.clone())
    }
}

/// What is open in `session`; `None` when nothing is, or only the sticker picker.
pub fn build(session: &Session, keymap: &Keymap) -> Option<PopupVm> {
    let name = super::open_popup(session)?;
    if let Some(menu) = session.menu {
        return Some(menu_popup(session, keymap, menu, session.menu_vm()?));
    }
    let drawer = session.drawer_vm()?;
    let mut vm = drawer_popup(drawer);
    // The first nine have a digit in the popups that only ask which one
    if matches!(session.overlay, Overlay::Report { .. }) && vm.input.is_none()
        || name == ComponentName::Picker
    {
        for (digit, entry) in ('1'..='9').zip(&mut vm.entries) {
            entry.keys = vec![Event::Key(KeyCode::Char(digit), KeyModifiers::NONE)];
        }
    }
    let side_keys: Vec<String> = (0..3)
        .map(|index| first_key(keymap, name, &Action::Popup(PopupOp::Side(index))))
        .collect();
    for entry in &mut vm.entries {
        entry.side_keys.clone_from(&side_keys);
    }
    Some(vm)
}

/// The key bound to `action` in `name`, the shortest one; empty when there is none.
fn first_key(keymap: &Keymap, name: ComponentName, action: &Action) -> String {
    shortest_first(keymap.get_key_of_single_action(name, action.clone()))
        .first()
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// `y` before `Ctrl+c`.
fn shortest_first(mut keys: Vec<Event>) -> Vec<Event> {
    keys.sort_by_key(|key| key.to_string().chars().count());
    keys
}

fn row_entry(row: DrawerRow) -> Entry {
    Entry {
        icon: row.icon,
        label: row.title,
        detail: row.subtitle,
        action: row.action.map(Action::Session),
        sides: row.sides,
        ..Entry::default()
    }
}

fn tab_entry(tab: DrawerTab) -> Entry {
    Entry {
        label: tab.label,
        active: tab.active,
        action: Some(Action::Session(tab.action)),
        ..Entry::default()
    }
}

fn drawer_popup(d: DrawerVm) -> PopupVm {
    let mut vm = PopupVm {
        title: d.title,
        subtitle: d.subtitle,
        code: d.qr.as_ref().map(Qr::lines).unwrap_or_default(),
        lines: d.lines,
        input: d.input,
        notice: d.notice,
        ..PopupVm::default()
    };
    if let Some(profile) = d.profile {
        vm.title = profile.name;
        vm.subtitle = profile.status;
        vm.fields = profile
            .fields
            .into_iter()
            .map(|(label, value)| (label.to_owned(), value))
            .collect();
        vm.entries
            .extend(profile.buttons.into_iter().map(tab_entry));
    }
    // Reactions are all there is to pick; other tabs change what is listed
    if d.rows.is_empty() && vm.input.is_none() && vm.entries.is_empty() {
        vm.entries.extend(d.tabs.into_iter().map(tab_entry));
    } else {
        vm.tabs = d.tabs;
    }
    vm.entries.extend(d.bulk.map(|row| Entry {
        bulk: true,
        ..row_entry(row)
    }));
    vm.entries.extend(d.rows.into_iter().map(row_entry));
    vm.entries.extend(d.grid.into_iter().map(|tile| Entry {
        label: tile.label,
        action: tile.action.map(Action::Session),
        ..Entry::default()
    }));
    vm.entries.extend(d.footer.map(row_entry));
    if let Some((heading, members)) = d.members {
        let mut heading = Some(heading);
        vm.entries.extend(members.into_iter().map(|member| {
            let role = member.role.map(|role| format!(" · {role}"));
            Entry {
                label: member.name,
                detail: format!("{}{}", member.status, role.unwrap_or_default()),
                active: member.online,
                action: Some(Action::Session(SessionAction::Open(Open::Profile(
                    member.user_id,
                )))),
                heading: heading.take().unwrap_or_default(),
                ..Entry::default()
            }
        }));
    }
    vm
}

fn menu_popup(session: &Session, keymap: &Keymap, menu: Menu, vm: MenuVm) -> PopupVm {
    let mut entries: Vec<Entry> = Vec::new();
    for item in vm.items {
        let editable = match &item.action {
            SessionAction::Message(MessageOp::Edit, id) => Some(*id),
            _ => None,
        };
        entries.push(Entry {
            label: item.label,
            danger: item.danger,
            armed: item.armed,
            keys: menu_keys(keymap, menu, &item.action),
            action: Some(Action::Session(item.action)),
            ..Entry::default()
        });
        entries.extend(editable.map(|id| Entry {
            label: t!("tui-popup-external-editor").to_owned(),
            keys: shortest_first(keymap.get_key_of_single_action(
                ComponentName::Chat,
                Action::SelectedMessage(MessageCommand::EditInEditor),
            )),
            action: Some(Action::EditInEditor(id)),
            ..Entry::default()
        }));
    }
    entries.extend(vm.reactions.into_iter().map(|(emoji, action)| Entry {
        label: t!("tui-popup-react", emoji = emoji),
        action: Some(Action::Session(action)),
        ..Entry::default()
    }));
    PopupVm {
        title: match menu {
            Menu::Message { .. } | Menu::Send => t!("tui-popup-message").to_owned(),
            Menu::Chat { chat_id } | Menu::OpenChat { chat_id } => session
                .store
                .name_from_chats(chat_id)
                .unwrap_or_else(|| t!("tui-popup-chat").to_owned()),
        },
        entries,
        ..PopupVm::default()
    }
}

/// The keys that do `action` to the selected chat or message without the menu.
fn menu_keys(keymap: &Keymap, menu: Menu, action: &SessionAction) -> Vec<Event> {
    let pane = match menu {
        Menu::Chat { .. } | Menu::OpenChat { .. } => ComponentName::ChatList,
        Menu::Message { .. } => ComponentName::Chat,
        Menu::Send => ComponentName::Prompt,
    };
    let keys = keymap
        .get_map_of(Some(pane))
        .iter()
        .filter(|(_, binding)| match binding {
            ActionBinding::Single { action: bound, .. } => {
                does(bound, menu).is_some_and(|bound| bound == *action)
            }
            ActionBinding::Multiple(_) => false,
        })
        .map(|(key, _)| key.clone())
        .collect();
    let mut keys = shortest_first(keys);
    keys.sort_by_key(|key| {
        let key = key.to_string();
        (key.chars().count(), key)
    });
    keys
}

/// What a pane's `bound` action does to the chat or message of `menu`.
fn does(bound: &Action, menu: Menu) -> Option<SessionAction> {
    match (bound, menu) {
        (Action::SelectedMessage(command), Menu::Message { message_id, .. }) => command
            .op()
            .map(|op| SessionAction::Message(op, message_id)),
        (Action::SelectedChat(command), Menu::Chat { chat_id } | Menu::OpenChat { chat_id }) => {
            Some(Session::chat_command(chat_id, *command))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
