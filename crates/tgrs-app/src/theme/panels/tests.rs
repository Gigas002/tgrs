use std::time::Duration;

use super::*;
use crate::theme::{
    buttons::{BuiltIn, Kind},
    tests,
};

fn read(toml: &str) -> (Panels, Vec<String>) {
    let (theme, warnings) = tests::read(toml);
    (theme.panels, warnings)
}

fn all(_: Panel) -> bool {
    true
}

fn built_in(buttons: &[Button]) -> Vec<BuiltIn> {
    let kind = |button: &Button| match button.kind {
        Kind::BuiltIn(button) => Some(button),
        Kind::Action(_) => None,
    };
    buttons.iter().filter_map(kind).collect()
}

#[test]
fn panels_are_where_telegram_has_them() {
    let (panels, _) = read("");
    assert_eq!(panels.at(Side::Left, all), [Panel::Folders, Panel::Chats]);
    assert_eq!(panels.at(Side::Right, all), [Panel::Info]);
    assert_eq!(panels.at(Side::Top, all), [Panel::Header, Panel::Pinned]);
    assert_eq!(
        panels.at(Side::Bottom, all),
        [Panel::Composer, Panel::Status]
    );
}

#[test]
fn a_panel_can_be_moved_resized_and_hidden() {
    let (panels, warnings) = read(
        "[panels.folders]\nside = 'right'\norder = 9\n[panels.chats]\nsize = 420\n\
         [panels.pinned]\nvisible = false\n[panels.header]\nside = 'bottom'\norder = 99",
    );
    assert_eq!(warnings, [""; 0]);
    assert_eq!(panels.at(Side::Left, all), [Panel::Chats]);
    assert_eq!(panels.at(Side::Right, all), [Panel::Info, Panel::Folders]);
    assert_eq!(panels.at(Side::Top, all), [Panel::Pinned]);
    let shown = |panel: Panel| panels.get(panel).visible;
    assert_eq!(panels.at(Side::Top, shown), []);
    assert_eq!(panels.at(Side::Bottom, all).last(), Some(&Panel::Header));
    assert_eq!(panels.get(Panel::Chats).size, 420.0);
}

#[test]
fn a_panel_shows_the_buttons_it_lists() {
    let (panels, warnings) = read(
        "[buttons.next]\ntext = '>'\naction = 'next_chat'\n\
         [panels.header]\nright = ['info', 'next']\n[panels.composer]\nleft = []",
    );
    assert_eq!(warnings, [""; 0]);
    let header = panels.get(Panel::Header);
    assert_eq!(built_in(&header.right), [BuiltIn::Info]);
    assert_eq!(header.right[1].text.as_deref(), Some(">"));
    let composer = panels.get(Panel::Composer);
    assert_eq!(composer.left, []);
    let usual = [BuiltIn::Picker, BuiltIn::Silent, BuiltIn::Send];
    assert_eq!(built_in(&composer.right), usual);
}

#[test]
fn a_wrong_place_is_skipped() {
    let (panels, warnings) = read(
        "[panels.dock]\n[panels.folders]\nside = 'top'\n[panels.chats]\nsize = 3\norder = 1.5\n\
         [panels.pinned]\nleft = ['send']\n[panels.header]\nleft = ['no_such']\n\
         [panels.info]\nvisible = false\n[panels.status]\norder = 1",
    );
    assert_eq!(panels, read("").0);
    assert_eq!(warnings.len(), 8, "{warnings:?}");
}

#[test]
fn chats_panel_can_be_horizontal_at_top_or_bottom() {
    let (panels, warnings) = read("[panels.chats]\nside = 'top'");
    assert_eq!(warnings, [""; 0]);
    assert_eq!(panels.get(Panel::Chats).side, Side::Top);
    assert_eq!(panels.get(Panel::Chats).size, 76.0);

    let (panels, warnings) = read("[panels.chats]\nside = 'bottom'\nsize = 92");
    assert_eq!(warnings, [""; 0]);
    assert_eq!(panels.get(Panel::Chats).side, Side::Bottom);
    assert_eq!(panels.get(Panel::Chats).size, 92.0);
}

#[test]
fn ux_panel_modes_can_be_configured() {
    let (defaults, warnings) = read("");
    assert_eq!(warnings, [""; 0]);
    assert_eq!(defaults.status_style, StatusStyle::Toast);
    assert_eq!(defaults.status_place, StatusPlace::Bottom);
    assert_eq!(defaults.status_time, Duration::from_secs(5));
    assert_eq!(defaults.info_mode, InfoMode::Modal);
    assert_eq!(defaults.info_rows, InfoRows::Explained);
    assert_eq!(defaults.info_profile, InfoProfile::Fields);
    assert!(defaults.info_ids);
    assert!(defaults.topics_avatar_strip);

    let (panels, warnings) = read(
        "[panels.status]\nstyle = 'bar'\nplace = 'middle'\nseconds = 1.5\n[panels.info]\nmode = 'panel'\nrows = 'plain'\nprofile = 'sections'\nids = false\n\
         [panels.chats]\ntopics_avatar_strip = false",
    );
    assert_eq!(warnings, [""; 0]);
    assert_eq!(panels.status_style, StatusStyle::Bar);
    assert_eq!(panels.status_place, StatusPlace::Middle);
    assert_eq!(panels.status_time, Duration::from_millis(1500));
    assert_eq!(panels.info_mode, InfoMode::Panel);
    assert_eq!(panels.info_rows, InfoRows::Plain);
    assert_eq!(panels.info_profile, InfoProfile::Sections);
    assert!(!panels.info_ids);
    assert!(!panels.topics_avatar_strip);
}
