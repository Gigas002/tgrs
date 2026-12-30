//! The composer under the chat: what you write, with its mode in the title (a message, a
//! reply, an edit) and the characters left; an inline bot's answers show over it.
//!
//! ```text
//! ┌ Message Ferris ──────────────────────────── 12 / 4096 ┐
//! │hello there, a draft message█                           │
//! └────────────────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::{Action, Modifiers},
    app::context::AppContext,
    app::event::Event,
    ui::component_name::ComponentName,
    ui::component_traits::{Component, HandleFocus},
};
use crossterm::event::KeyCode;
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tgrs_app::{
    attachment, clipboard,
    session::{Action as SessionAction, Input as SessionInput, Open, overlay::Overlay},
};
use tokio::sync::mpsc::UnboundedSender;
use unicode_width::UnicodeWidthChar;

/// `DirSelection` is an enum that represents the direction of the selection.
/// It is used to keep track of the direction of the selection when the user
/// is selecting text.
#[derive(Debug, Clone, Eq, PartialEq)]
enum DirSelection {
    /// The user is not selecting text.
    Empty,
    /// The user is selecting text to the left.
    Left,
    /// The user is selecting text to the right.
    Right,
    /// The user is selecting text up.
    Up,
    /// The user is selecting text down.
    Down,
}
/// `InputCell` is a struct that represents a cell of the input.
/// It is responsible for managing the input cell of the prompt.
#[derive(Debug, Clone, Eq, PartialEq)]
struct InputCell {
    /// The character of the input cell.
    c: char,
    /// A flag indicating whether the input cell is selected or not.
    selected: bool,
}
/// `Input` is a struct that represents the input of a prompt.
/// It is responsible for managing the input of the prompt.
struct Input {
    /// The text of the input.
    text: Vec<Vec<InputCell>>,
    /// The cursor position of the input.
    cursor: (usize, usize),
    /// The area of the component where the input is displayed.
    area_input: Rect,
    /// An enum that represents the direction of the selection.
    /// Implicitly, it is used to keep track whether the user is selecting text
    /// or not.
    dir_selection: DirSelection,
}
/// Implement the `Input` struct.
impl Input {
    /// Returns the rendered width of a line in terminal columns.
    fn line_display_width(line: &[InputCell]) -> usize {
        line.iter().map(|cell| cell.c.width().unwrap_or(0)).sum()
    }
    /// Get the text of the `Input` struct.
    fn text(&self) -> &Vec<Vec<InputCell>> {
        &self.text
    }
    /// Insert a character at the cursor. Long lines are only wrapped on
    /// screen: the text keeps the line breaks that were typed.
    fn insert(&mut self, c: char) {
        self.text[self.cursor.1].insert(self.cursor.0, InputCell { c, selected: false });
        self.cursor.0 += 1;
    }
    /// Insert a newline into the `Input` struct.
    /// A newline is inserted at the current cursor position.
    /// The text after the cursor position is moved to the next line.
    fn insert_newline(&mut self) {
        // Split the current line at the cursor position
        let line = &mut self.text[self.cursor.1];
        let right = line[self.cursor.0..].to_vec();
        line.truncate(self.cursor.0);
        // Insert a new empty line after the current line
        self.text.insert(self.cursor.1 + 1, right);
        // Move cursor to the start of the new line
        self.cursor.0 = 0;
        self.cursor.1 += 1;
    }
    /// Delete the character before the cursor position.
    fn backspace(&mut self) {
        if self.cursor.0 == 0 {
            if self.cursor.1 > 0 {
                let line = self.text.remove(self.cursor.1);
                self.cursor.1 -= 1;
                self.cursor.0 = self.text[self.cursor.1].len();
                self.text[self.cursor.1].extend(line);
            }
        } else {
            self.text[self.cursor.1].remove(self.cursor.0 - 1);
            self.cursor.0 -= 1;
        }
    }
    /// Delete the character next to the cursor position.
    fn delete(&mut self) {
        if self.cursor.0 == self.text[self.cursor.1].len() {
            if self.cursor.1 < self.text.len() - 1 {
                let line = self.text.remove(self.cursor.1 + 1);
                self.text[self.cursor.1].extend(line);
            }
        } else {
            self.text[self.cursor.1].remove(self.cursor.0);
        }
    }
    /// Move the cursor to the left.
    fn move_cursor_left(&mut self) {
        if self.cursor.0 > 0 {
            self.cursor.0 -= 1;
        }
    }
    /// Move the cursor to the right.
    fn move_cursor_right(&mut self) {
        if self.cursor.0 < self.text[self.cursor.1].len() {
            self.cursor.0 += 1;
        }
    }
    /// Move the cursor up.
    fn move_cursor_up(&mut self) {
        if self.cursor.1 > 0 {
            // Handle moving cursor to the left if the current line is shorter
            // than the previous line.
            if self.cursor.0 > self.text[self.cursor.1 - 1].len() {
                self.cursor.0 = self.text[self.cursor.1 - 1].len();
            }
            self.cursor.1 -= 1;
        }
    }
    /// Move the cursor down.
    fn move_cursor_down(&mut self) {
        if self.cursor.1 < self.text.len() - 1 {
            // Handle moving cursor to the left if the current line is shorter
            // than the next line.
            if self.cursor.0 > self.text[self.cursor.1 + 1].len() {
                self.cursor.0 = self.text[self.cursor.1 + 1].len();
            }
            self.cursor.1 += 1;
        }
    }
    /// Move the cursor to the previous word.
    fn move_cursor_to_previous_word(&mut self) {
        let line = &self.text[self.cursor.1];
        let mut i = self.cursor.0;
        while i > 0 && line[i - 1].c.is_whitespace() {
            i -= 1;
        }
        while i > 0 && !line[i - 1].c.is_whitespace() {
            i -= 1;
        }
        self.cursor.0 = i;
    }
    /// Move the cursor to the next word.
    fn move_cursor_to_next_word(&mut self) {
        let line = &self.text[self.cursor.1];
        let mut i = self.cursor.0;
        while i < line.len() && line[i].c.is_whitespace() {
            i += 1;
        }
        while i < line.len() && !line[i].c.is_whitespace() {
            i += 1;
        }
        self.cursor.0 = i;
    }
    /// Move the cursor to the end of the line.
    fn move_cursor_to_end(&mut self) {
        self.cursor.0 = self.text[self.cursor.1].len();
    }
    /// Move the cursor to the end of the last line.
    fn move_cursor_to_text_end(&mut self) {
        let last = self.text.len().saturating_sub(1);
        self.cursor = (self.text.get(last).map_or(0, Vec::len), last);
    }
    /// Move the cursor to the start of the line.
    fn move_cursor_to_start(&mut self) {
        self.cursor.0 = 0;
    }
    /// Delete the previous word.
    fn delete_previous_word(&mut self) {
        let line = &mut self.text[self.cursor.1];
        let mut i = self.cursor.0;
        while i > 0 && line[i - 1].c.is_whitespace() {
            i -= 1;
        }
        while i > 0 && !line[i - 1].c.is_whitespace() {
            i -= 1;
        }
        line.drain(i..self.cursor.0);
        self.cursor.0 = i;
    }
    /// The text as rows `width` columns wide: (line, first cell, end cell)
    /// for each, and the row and column of the cursor. A row leaves a column
    /// free for the cursor at its end.
    fn rows(&self, width: usize) -> (Vec<(usize, usize, usize)>, usize, usize) {
        let room = width.saturating_sub(1).max(1);
        let mut rows = Vec::with_capacity(self.text.len());
        let (mut cursor_row, mut cursor_col) = (0, 0);
        for (index, line) in self.text.iter().enumerate() {
            let first_row = rows.len();
            let mut start = 0;
            let mut used = 0;
            for (i, cell) in line.iter().enumerate() {
                let w = cell.c.width().unwrap_or(0);
                if used + w > room && i > start {
                    rows.push((index, start, i));
                    start = i;
                    used = 0;
                }
                used += w;
            }
            rows.push((index, start, line.len()));
            if index == self.cursor.1 {
                // The row of the line the cursor is in; at a row's end it stays there
                let row = (first_row..rows.len())
                    .find(|&row| self.cursor.0 < rows[row].2)
                    .unwrap_or(rows.len() - 1);
                cursor_row = row;
                cursor_col = Self::line_display_width(&line[rows[row].1..self.cursor.0]);
            }
        }
        (rows, cursor_row, cursor_col)
    }
    /// Move the cursor to the left and toggle the selection.
    fn move_cursor_left_and_toggle_selection(&mut self) {
        if self.cursor.0 > 0 {
            self.cursor.0 -= 1;
            self.text[self.cursor.1][self.cursor.0].selected =
                !self.text[self.cursor.1][self.cursor.0].selected;
        }
        self.dir_selection = DirSelection::Left;
    }
    /// Move the cursor to the right and toggle the selection.
    fn move_cursor_right_and_toggle_selection(&mut self) {
        if self.cursor.0 < self.text[self.cursor.1].len() {
            self.text[self.cursor.1][self.cursor.0].selected =
                !self.text[self.cursor.1][self.cursor.0].selected;
            self.cursor.0 += 1;
        }
        self.dir_selection = DirSelection::Right;
    }
    // Move the cursor to the previous word and toggle the selection.
    fn move_cursor_to_previous_word_and_toggle_selection(&mut self) {
        let line = &self.text[self.cursor.1];
        let mut i = self.cursor.0;
        while i > 0 && line[i - 1].c.is_whitespace() {
            i -= 1;
        }
        while i > 0 && !line[i - 1].c.is_whitespace() {
            i -= 1;
        }
        for cell in &mut self.text[self.cursor.1][i..self.cursor.0] {
            cell.selected = !cell.selected;
        }
        self.cursor.0 = i;
        self.dir_selection = DirSelection::Left;
    }
    /// Move the cursor to the next word and toggle the selection.
    fn move_cursor_to_next_word_and_toggle_selection(&mut self) {
        let line = &self.text[self.cursor.1];
        let mut i = self.cursor.0;
        while i < line.len() && line[i].c.is_whitespace() {
            i += 1;
        }
        while i < line.len() && !line[i].c.is_whitespace() {
            i += 1;
        }
        for cell in &mut self.text[self.cursor.1][self.cursor.0..i] {
            cell.selected = !cell.selected;
        }
        self.cursor.0 = i;
        self.dir_selection = DirSelection::Right;
    }
    /// Move the cursor up and toggle the selection.
    fn move_cursor_up_and_toggle_selection(&mut self) {
        if self.cursor.1 > 0 {
            self.toggle_selection_from_cursor_to_start_of_line();
            self.move_cursor_up();
            self.toggle_selection_from_end_of_line_to_cursor();
            self.dir_selection = DirSelection::Up;
        }
    }
    /// Move the cursor down and toggle the selection.
    fn move_cursor_down_and_toggle_selection(&mut self) {
        if self.cursor.1 < self.text.len() - 1 {
            self.toggle_selection_from_cursor_to_end_of_line();
            self.move_cursor_down();
            self.toggle_selection_from_start_of_line_to_cursor();
            self.dir_selection = DirSelection::Down;
        }
    }
    /// Toggle the selection from the cursor to the start of the line.
    fn toggle_selection_from_cursor_to_start_of_line(&mut self) {
        for cell in &mut self.text[self.cursor.1][..self.cursor.0] {
            cell.selected = !cell.selected;
        }
    }
    /// Toggle the selection from the cursor to the end of the line.
    fn toggle_selection_from_cursor_to_end_of_line(&mut self) {
        for cell in &mut self.text[self.cursor.1][self.cursor.0..] {
            cell.selected = !cell.selected;
        }
    }
    /// Toggle the selection from the start of the line to the cursor.
    fn toggle_selection_from_start_of_line_to_cursor(&mut self) {
        for cell in &mut self.text[self.cursor.1][..self.cursor.0] {
            cell.selected = !cell.selected;
        }
    }
    /// Toggle the selection from the end of the line to the cursor.
    fn toggle_selection_from_end_of_line_to_cursor(&mut self) {
        for cell in &mut self.text[self.cursor.1][self.cursor.0..] {
            cell.selected = !cell.selected;
        }
    }
    /// Unselect all the text.
    fn unselect_all(&mut self) {
        if self.dir_selection != DirSelection::Empty {
            for line in &mut self.text {
                for cell in line {
                    cell.selected = false;
                }
            }
            self.dir_selection = DirSelection::Empty;
        }
    }
    /// Copy the selected text of the `Input` struct.
    /// The selected text is copied to the clipboard.
    fn copy_selected(&self) {
        let mut text = String::new();
        for (i, line) in self.text.iter().enumerate() {
            for cell in line {
                if cell.selected {
                    text.push(cell.c);
                }
            }
            if i < self.text.len() - 1 {
                text.push('\n');
            }
        }
        if let Err(e) = clipboard::set_text(text) {
            tracing::warn!("can't copy the prompt: {e}");
        }
    }
    /// Paste text into the `Input` struct, stripping terminal escape sequences
    /// and control characters.
    /// The text is pasted at the current cursor position.
    fn paste(&mut self, text: String) {
        let clean = crate::ui::terminal::sanitize_terminal_text(&text);
        for c in clean.chars() {
            if c == '\n' {
                self.insert_newline();
            } else {
                self.insert(c);
            }
        }
    }
    /// Replaces the text, lines split at `\n`, with the cursor at its end
    /// to carry on writing.
    fn set_text(&mut self, message: &str) {
        self.text = message
            .split('\n')
            .map(|line| {
                line.chars()
                    .map(|c| InputCell { c, selected: false })
                    .collect()
            })
            .collect();
        self.move_cursor_to_text_end();
    }

    /// Convert the text of the `Input` struct to a string.
    /// Lines are joined with newlines so multiline input is sent as a single message.
    fn text_to_string(&self) -> String {
        // TODO: Parse into markdown
        self.text
            .iter()
            .map(|line| line.iter().map(|c| c.c).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
}
/// Implement the `Default` trait for the `Input` struct.
impl Default for Input {
    fn default() -> Self {
        Self {
            text: vec![vec![]],
            cursor: (0, 0),
            area_input: Rect::default(),
            dir_selection: DirSelection::Empty,
        }
    }
}
/// `PromptWindow` is a struct that represents a window for displaying a prompt.
/// It is responsible for managing the layout and rendering of the prompt
/// window.
pub struct PromptWindow {
    /// The application context.
    app_context: Arc<AppContext>,
    /// The name of the `PromptWindow`.
    name: String,
    /// An unbounded sender that send action for processing.
    action_tx: Option<UnboundedSender<Action>>,
    /// Indicates whether the `PromptWindow` is focused or not.
    focused: bool,
    /// The keys that allows the `PromptWindow` to be focused.
    focused_keys: Vec<Event>,
    /// The current input of the `PromptWindow`.
    input: Input,
    /// The pasted text that named the files being sent, put back when they aren't.
    dropped: Option<String>,
    /// The highlighted answer of an inline bot.
    inline_selected: usize,
}

/// Implement the `PromptWindow` struct.
impl PromptWindow {
    /// Create a new instance of the `PromptWindow` struct.
    ///
    /// # Arguments
    /// * `app_context` - An Arc wrapped AppContext struct.
    ///
    /// # Returns
    /// * `Self` - The new instance of the `PromptWindow` struct.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let name = "".to_string();
        let action_tx = None;
        let focused = false;
        // From the chat, where the hint is read; short keys like `i` first
        let mut focused_keys = app_context.keymap_config().get_key_of_single_action(
            ComponentName::Chat,
            Action::FocusComponent(ComponentName::Prompt),
        );
        focused_keys.sort_by_key(|key| {
            let name = key.to_string();
            (name.len(), name)
        });

        let input = Input::default();

        PromptWindow {
            app_context,
            name,
            action_tx,
            focused,
            focused_keys,
            input,
            dropped: None,
            inline_selected: 0,
        }
    }

    /// Tells the session what is written, when that changed.
    fn text_changed(&mut self) {
        let text = self.input.text_to_string();
        if self.app_context.session().composer.text != text {
            self.inline_selected = 0;
            self.app_context.act(SessionAction::SetComposerText(text));
        }
    }

    /// How many answers an inline bot shows; none once they are closed.
    fn inline_results(&self) -> usize {
        self.app_context
            .session()
            .composer
            .inline_query
            .as_ref()
            .and_then(|query| query.response.as_ref())
            .map_or(0, |response| response.results.len())
    }

    /// Sends the highlighted answer of an inline bot, or what is written.
    fn submit(&mut self) {
        self.input.unselect_all();
        self.text_changed();
        let results = self.inline_results();
        self.app_context.act(if results > 0 {
            SessionAction::SendInlineResult(self.inline_selected.min(results - 1))
        } else {
            SessionAction::SendComposer
        });
    }

    /// Esc: closes a bot's answers, then gives up the reply or the edit and goes back to the
    /// chat.
    fn escape(&self) {
        let (inline, busy) = {
            let session = self.app_context.session();
            let composer = &session.composer;
            (
                composer.inline_query.is_some(),
                composer.reply_to.is_some() || composer.editing.is_some(),
            )
        };
        if inline {
            self.app_context.act(SessionAction::CloseInlineResults);
        } else if busy {
            self.app_context.act(SessionAction::CancelReplyEdit);
            let _ = self
                .app_context
                .action_tx()
                .send(Action::FocusComponent(ComponentName::Chat));
        }
    }

    /// Pasted text that names files sends them, unless a message is being edited.
    fn paste(&mut self, text: String) {
        self.input.unselect_all();
        let editing = self.app_context.session().composer.editing.is_some();
        match attachment::dropped_files(&text) {
            Some(paths) if !editing && self.app_context.store().open_chat_id_i64() != 0 => {
                let paths = paths.iter().map(|p| p.display().to_string()).collect();
                self.dropped = Some(text);
                self.app_context.act(SessionAction::DropFiles(paths));
            }
            _ => {
                self.input.paste(text);
                self.text_changed();
            }
        }
    }

    /// Set the name of the `PromptWindow`.
    ///
    /// # Arguments
    /// * `name` - The name of the `PromptWindow`
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `PromptWindow`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }
    /// Handles a key typed in the prompt.
    /// Handles a key in the prompt; returns `false` if the key delegated to a session action
    /// that replaces the prompt's text (such as `EditLastOwn`), so `text_changed` must not
    /// overwrite it with the old buffer.
    fn key(&mut self, key_code: KeyCode, modifiers: Modifiers) -> bool {
        let results = self.inline_results();
        match (key_code, modifiers) {
            (KeyCode::Esc, ..) => self.escape(),
            // The answers of an inline bot are over the prompt
            (KeyCode::Up, Modifiers { shift: false, .. }) if results > 0 => {
                self.inline_selected = self.inline_selected.saturating_sub(1);
            }
            (KeyCode::Down, Modifiers { shift: false, .. }) if results > 0 => {
                self.inline_selected = (self.inline_selected + 1).min(results - 1);
            }
            (KeyCode::Home, ..)
            | (
                KeyCode::Char('b'),
                Modifiers {
                    shift: true,
                    super_: true,
                    ..
                },
            )
            | (
                KeyCode::Char('b'),
                Modifiers {
                    control: true,
                    alt: true,
                    ..
                },
            )
            | (KeyCode::Char('a'), Modifiers { control: true, .. }) => {
                self.input.unselect_all();
                self.input.move_cursor_to_start();
            }

            (KeyCode::End, ..)
            | (
                KeyCode::Char('f'),
                Modifiers {
                    shift: true,
                    super_: true,
                    ..
                },
            )
            | (
                KeyCode::Char('f'),
                Modifiers {
                    control: true,
                    alt: true,
                    ..
                },
            )
            | (KeyCode::Char('e'), Modifiers { control: true, .. }) => {
                self.input.unselect_all();
                self.input.move_cursor_to_end();
            }

            (
                KeyCode::Left,
                Modifiers {
                    shift: true,
                    control: true,
                    ..
                },
            ) => {
                self.input
                    .move_cursor_to_previous_word_and_toggle_selection();
            }

            (
                KeyCode::Right,
                Modifiers {
                    shift: true,
                    control: true,
                    ..
                },
            ) => {
                self.input.move_cursor_to_next_word_and_toggle_selection();
            }

            (KeyCode::Left, Modifiers { shift: true, .. }) => {
                self.input.move_cursor_left_and_toggle_selection();
            }

            (KeyCode::Right, Modifiers { shift: true, .. }) => {
                self.input.move_cursor_right_and_toggle_selection();
            }

            (KeyCode::Up, Modifiers { shift: true, .. }) => {
                self.input.move_cursor_up_and_toggle_selection();
            }

            (KeyCode::Down, Modifiers { shift: true, .. }) => {
                self.input.move_cursor_down_and_toggle_selection();
            }

            (KeyCode::Char('c'), Modifiers { control: true, .. }) => {
                self.input.copy_selected();
                self.input.unselect_all();
            }

            (KeyCode::Char('v'), Modifiers { control: true, .. }) => {
                if let Some(text) = clipboard::text() {
                    self.input.paste(text);
                }
            }

            (KeyCode::Left | KeyCode::Char('b'), Modifiers { control: true, .. }) => {
                self.input.unselect_all();
                self.input.move_cursor_to_previous_word();
            }

            (KeyCode::Right | KeyCode::Char('f'), Modifiers { control: true, .. }) => {
                self.input.unselect_all();
                self.input.move_cursor_to_next_word();
            }

            // Ctrl+J is a newline, like Shift/Ctrl/Alt+Enter (Enter sends)
            (KeyCode::Char('j'), Modifiers { control: true, .. }) => {
                self.input.unselect_all();
                self.input.insert_newline();
            }

            (KeyCode::Backspace, Modifiers { control: true, .. })
            | (KeyCode::Char('h'), Modifiers { control: true, .. })
            | (KeyCode::Char('w'), Modifiers { control: true, .. }) => {
                self.input.unselect_all();
                self.input.delete_previous_word();
            }

            (
                KeyCode::Char(c),
                Modifiers {
                    alt: false,
                    control: false,
                    meta: false,
                    super_: false,
                    hyper: false,
                    ..
                },
            ) => {
                self.input.unselect_all();
                self.input.insert(c);
            }

            (KeyCode::Backspace, ..) => {
                self.input.unselect_all();
                self.input.backspace();
            }

            (KeyCode::Delete, ..) => {
                self.input.unselect_all();
                self.input.delete();
            }

            (KeyCode::Char('r'), Modifiers { alt: true, .. }) => {
                // Alt+R from prompt: search the chat's messages
                self.input.unselect_all();
                self.app_context
                    .act(SessionAction::Open(Open::SearchMessages));
            }
            (KeyCode::Enter, ..) => {
                self.input.unselect_all();
                self.input.insert_newline();
            }

            (KeyCode::Left, ..) => {
                self.input.unselect_all();
                self.input.move_cursor_left();
            }

            (KeyCode::Right, ..) => {
                self.input.unselect_all();
                self.input.move_cursor_right();
            }

            (KeyCode::Up, ..) => {
                self.input.unselect_all();
                if self.input.text_to_string().is_empty() {
                    self.app_context.act(SessionAction::EditLastOwn);
                    return false;
                }
                self.input.move_cursor_up();
            }

            (KeyCode::Down, ..) => {
                self.input.unselect_all();
                self.input.move_cursor_down();
            }
            _ => {}
        }
        true
    }

    /// Update the input area of the `PromptWindow`.
    /// It is used to update the input area of the `PromptWindow` when a new
    /// line is inserted or deleted.
    ///
    /// # Arguments
    /// * `area_input` - The new input area of the `PromptWindow`.
    pub fn update_input(&mut self, area_input: Rect) {
        if self.input.area_input != area_input {
            self.input.area_input = area_input;
        }
    }
}

/// Implement the `HandleFocus` trait for the `PromptWindow` struct.
/// This trait allows the `PromptWindow` to be focused or unfocused.
impl HandleFocus for PromptWindow {
    /// Set the `focused` flag for the `PromptWindow`.
    fn focus(&mut self) {
        self.focused = true;
    }
    /// Set the `focused` flag for the `PromptWindow`.
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Implement the `Component` trait for the `ChatListWindow` struct.
impl Component for PromptWindow {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> std::io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::PromptSendMessage => self.submit(),
            Action::PromptCopy => {
                self.input.copy_selected();
                self.input.unselect_all();
            }
            Action::Key(key_code, modifiers) => {
                if self.key(key_code, modifiers) {
                    self.text_changed();
                }
            }
            Action::Paste(text) => self.paste(text),
            // The session's text: a draft, a message to edit, nothing once it's sent
            Action::SetInput(SessionInput::Composer, text) => {
                if self.input.text_to_string() != text {
                    self.input.unselect_all();
                    self.input.set_text(&text);
                }
            }
            Action::SessionChanged => {
                let sending = matches!(
                    self.app_context.session().overlay,
                    Overlay::SendAsPrompt { .. }
                );
                if !sending {
                    self.dropped = None;
                }
            }
            Action::FilesNotSent => {
                if let Some(text) = self.dropped.take() {
                    self.input.paste(text);
                    self.text_changed();
                }
            }
            Action::PromptOpenEditor => {
                let text = self.input.text_to_string();
                let _ = self.app_context.action_tx().send(Action::OpenEditor(text));
            }
            Action::EditorClosed(edited) => match edited {
                Ok(text) => {
                    self.input.unselect_all();
                    self.input.set_text(&text);
                    self.text_changed();
                }
                Err(message) => {
                    if let Some(tx) = self.action_tx.as_ref() {
                        let _ = tx.send(Action::ErrorMessage(message));
                    }
                }
            },
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        self.update_input(area);
        let vm = view_model::build(self, area);
        // The layout makes room for the wrapped text from the next frame on
        if self.app_context.set_prompt_extra_rows(vm.extra_rows) {
            self.app_context.mark_dirty();
        }
        view::draw(frame, area, &self.app_context.look().theme, &vm);
        if let Some(inline) = view_model::inline(self) {
            view::draw_inline(frame, area, &self.app_context.look().theme, &inline);
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
