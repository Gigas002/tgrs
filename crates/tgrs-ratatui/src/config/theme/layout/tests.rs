use super::*;
use crate::config::theme::{ThemeFile, parse};

fn read(toml: &str) -> (ThemeFile, Vec<String>) {
    parse(&toml::from_str(toml).unwrap())
}

#[test]
fn the_panes_have_sizes_and_an_order() {
    let (file, warnings) = read(
        "[ui.panes]\nchats = 30\narchive = 10\ntopics = 15\ncomposer = 5\n\
         order = ['topics', 'chats']",
    );
    assert_eq!(warnings, [""; 0]);
    let panes = Panes {
        chats: 30,
        archive: 10,
        topics: 15,
        composer: 5,
        order: [Pane::Topics, Pane::Chats, Pane::Archive],
    };
    assert_eq!(*file.panes(), panes);
}

#[test]
fn the_title_bar_can_be_moved_and_hidden() {
    let (file, warnings) =
        read("[ui.title_bar]\nvisible = false\nside = 'bottom'\nright = ['unread']");
    assert_eq!(warnings, [""; 0]);
    let title_bar = TitleBar {
        visible: false,
        side: Side::Bottom,
        listed: Listed {
            right: vec!["unread".into()],
            ..TitleBar::default().listed
        },
    };
    assert_eq!(*file.title_bar(), title_bar);
}

#[test]
fn what_a_terminal_cant_do_is_skipped() {
    let (file, warnings) = read(
        "[ui.panes]\nchats = 5\ncomposer = 200\nfolders = 10\norder = ['info', 'archive']\n\
         [ui.title_bar]\nside = 'left'\nsize = 3\n[ui.status_bar]\nside = 'top'\nleft = 'hints'",
    );
    assert_eq!(warnings.len(), 8, "{warnings:#?}");
    let order = [Pane::Archive, Pane::Chats, Pane::Topics];
    assert_eq!(
        *file.panes(),
        Panes {
            order,
            ..Panes::default()
        }
    );
    assert_eq!(*file.title_bar(), TitleBar::default());
    assert_eq!(*file.status_bar(), Listed::status());
}

#[test]
fn the_example_shows_the_defaults() {
    let example = include_str!("../../../../../../examples/theme.toml");
    let (_, terminal) = example.split_once("## The terminal").unwrap();
    for section in ["[ui.panes]", "[ui.title_bar]", "[ui.status_bar]"] {
        let (_, fields) = terminal.split_once(&format!("# {section}\n")).unwrap();
        let fields = fields.lines().take_while(|line| !line.is_empty());
        let entries = fields.filter(|line| line.contains(" = "));
        let toml: String = entries.map(|line| format!("{}\n", &line[2..])).collect();
        let (file, warnings) = read(&format!("{section}\n{toml}"));
        assert_eq!(warnings, [""; 0]);
        assert_eq!(file, ThemeFile::default());
        assert!(toml.lines().count() > 1, "{section}");
    }
}
