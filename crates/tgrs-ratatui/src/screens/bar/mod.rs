//! A line made of the items and buttons that the theme lists: the title bar and the status
//! bar.
//!
//! ```text
//!  tgrs - v0.2.0  Connected as Ferris                         3 unread messages  Archive
//! ```

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Position, Rect},
};
use tgrs_app::session::{Action as SessionAction, Open, view_model::button::Press};

use crate::{
    app::{action::Action, context::AppContext},
    settings::look::BarItem,
    ui::component_name::ComponentName,
};

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;

use view_model::Piece;

/// A bar as it was last drawn.
#[derive(Debug, Default)]
pub struct Bar {
    /// Where its buttons are, and what they do.
    buttons: Vec<(Rect, Press)>,
}

impl Bar {
    /// Draws `[left, right]` on the line `area`, as they are now.
    pub fn draw(
        &mut self,
        frame: &mut Frame<'_>,
        area: Rect,
        app_context: &AppContext,
        items: &[Vec<BarItem>; 2],
    ) {
        let pieces = items.each_ref().map(|items| {
            let pieces = items.iter();
            pieces
                .filter_map(|item| view_model::build(app_context, item))
                .collect()
        });
        self.draw_pieces(frame, area, app_context, pieces);
    }

    /// Draws `[left, right]` on the line `area`.
    pub fn draw_pieces(
        &mut self,
        frame: &mut Frame<'_>,
        area: Rect,
        app_context: &AppContext,
        pieces: [Vec<Piece>; 2],
    ) {
        let areas = view::draw(frame, area, &app_context.look().theme, &pieces);
        let pieces = pieces.into_iter().flatten().zip(areas);
        self.buttons = pieces
            .filter_map(|(piece, area)| Some((area, piece.press?)))
            .collect();
    }

    /// Does what the button under a click is for.
    pub fn click(&self, app_context: &AppContext, mouse: MouseEvent) {
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        let at = Position::new(mouse.column, mouse.row);
        let Some((_, press)) = self.buttons.iter().find(|(area, _)| area.contains(at)) else {
            return;
        };
        for action in actions(press) {
            let _ = app_context.action_tx().send(action);
        }
    }
}

/// What `press` is in the terminal, which has panes and popups of its own for some of what
/// the other frontends do.
fn actions(press: &Press) -> Vec<Action> {
    let action = match press {
        Press::Do(action) => match &**action {
            SessionAction::PickFiles => Action::ShowFileUploadExplorer,
            SessionAction::ToggleArchiveFolder => Action::ToggleArchiveList,
            SessionAction::ToggleForumTopics(_) => Action::ToggleTopicList,
            SessionAction::Open(Open::MainMenu) => Action::ShowLeaderMenu,
            SessionAction::Open(Open::CommandGuide) => Action::ShowCommandGuide,
            SessionAction::Open(Open::EditProfile) => Action::ShowEditProfile,
            SessionAction::FocusChatFilter => {
                let list = Action::FocusComponent(ComponentName::ChatList);
                return vec![list, Action::ChatListSearch];
            }
            // The composer takes it, and only while it has the focus
            SessionAction::SendComposer => {
                let prompt = Action::FocusComponent(ComponentName::Prompt);
                return vec![prompt, Action::PromptSendMessage];
            }
            action => Action::Session(action.clone()),
        },
        Press::Menu(menu) => Action::Session(SessionAction::OpenMenu(*menu)),
        Press::Picker => Action::ShowStickerPicker,
    };
    vec![action]
}
