//! How the fields of forms are drawn.

use std::cell::Cell;

use gpui::Pixels;

/// What a theme sets for the fields of forms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Form {
    /// A line under the text instead of a box.
    pub underlined: bool,
    /// The size of what is typed; `None` for that of other text boxes.
    pub text_size: Option<Pixels>,
}

thread_local! {
    /// GPUI draws on one thread.
    static FORM: Cell<Form> = const {
        Cell::new(Form {
            underlined: false,
            text_size: None,
        })
    };
}

impl Form {
    /// What is drawn afterwards on the same thread has these fields.
    pub fn install(self) {
        FORM.set(self);
    }

    /// The fields the theme asks for.
    pub fn get() -> Self {
        FORM.get()
    }
}
