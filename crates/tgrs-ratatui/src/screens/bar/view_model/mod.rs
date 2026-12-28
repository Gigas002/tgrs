//! What each item of a bar says now.

use tgrs_app::session::view_model::{button::Press, chat::unread_label};
use tgrs_i18n::t;

use crate::{
    app::context::AppContext,
    screens::status_bar::view_model::hints,
    settings::{HighlightGroup, look::BarItem},
};

#[cfg(test)]
mod tests;

/// An item as drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Its texts and their looks.
    pub spans: Vec<(String, HighlightGroup)>,
    /// What a click does, for a button.
    pub press: Option<Press>,
}

impl Piece {
    /// A piece that only says something.
    pub fn text(spans: Vec<(String, HighlightGroup)>) -> Self {
        Self { spans, press: None }
    }
}

/// `item` as it is now; `None` if it has nothing to say.
pub fn build(app_context: &AppContext, item: &BarItem) -> Option<Piece> {
    let store = app_context.store();
    let label = |text: String| vec![(format!(" {text} "), HighlightGroup::HeaderLabel)];
    Some(Piece::text(match item {
        BarItem::Program => {
            let title = concat!(" tgrs - v", env!("CARGO_PKG_VERSION"), " ");
            vec![(title.to_owned(), HighlightGroup::HeaderTitle)]
        }
        BarItem::Account => match store.my_name() {
            Some(name) => {
                let mut spans = label(t!("tui-title-bar-connected-as").to_owned());
                spans.push((format!("{name} "), HighlightGroup::Strong));
                spans
            }
            None => vec![(
                format!(" {} ", t!("tui-title-bar-loading")),
                HighlightGroup::HeaderWarning,
            )],
        },
        BarItem::Chat => label(store.name_of_open_chat_id()?),
        BarItem::Folder => label(app_context.session().sidebar.folder.label().to_owned()),
        BarItem::Unread => {
            let unread = usize::try_from(app_context.session().unread).ok();
            label(unread_label(unread.filter(|unread| *unread > 0)?))
        }
        BarItem::Hints => {
            let mut spans = vec![(" ".to_owned(), HighlightGroup::Hint)];
            for (i, hint) in hints(app_context).into_iter().enumerate() {
                if i > 0 {
                    spans.push((" · ".to_owned(), HighlightGroup::Decoration));
                }
                spans.push((hint.key, HighlightGroup::Shortcut));
                spans.push((format!(" {}", hint.label), HighlightGroup::Hint));
            }
            spans
        }
        BarItem::Button(button) => {
            let vm = app_context.session().button_vm(button)?;
            let group = if vm.active {
                HighlightGroup::HeaderTitle
            } else {
                HighlightGroup::Shortcut
            };
            return Some(Piece {
                spans: vec![(format!(" {} ", vm.text?), group)],
                press: Some(vm.press),
            });
        }
    }))
}
