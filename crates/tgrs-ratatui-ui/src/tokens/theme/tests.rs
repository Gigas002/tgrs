use super::*;

fn theme(definitions: &[HighlightDefinition; HighlightGroup::COUNT]) -> (Theme, Vec<String>) {
    let mut warnings = Vec::new();
    let theme = Theme::new(
        definitions,
        None,
        [None; BorderSurface::COUNT],
        DEFAULT_SELECTION_MARKER,
        &mut warnings,
    );
    (theme, warnings)
}

#[test]
fn defaults_follow_the_terminal() {
    let theme = Theme::default();
    assert_eq!(
        theme.style(HighlightGroup::Normal),
        Style::default().fg(Color::Reset).bg(Color::Reset)
    );
    assert_eq!(theme.style(HighlightGroup::Error).fg, Some(Color::Red));
    assert_eq!(theme.selection_marker(), "▸ ");
    assert!(theme.background_is_cleared(HighlightGroup::Selection));
}

#[test]
fn a_group_inherits_its_link_and_sets_its_own_on_top() {
    let mut definitions = default_definitions();
    definitions[HighlightGroup::Error as usize] = HighlightDefinition {
        link: Some(HighlightGroup::Warning),
        style: Style::default().add_modifier(Modifier::BOLD),
        ..HighlightDefinition::default()
    };
    let (theme, warnings) = theme(&definitions);
    assert!(warnings.is_empty());
    let error = theme.style(HighlightGroup::Error);
    assert_eq!(error.fg, theme.style(HighlightGroup::Warning).fg);
    assert!(error.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn a_link_cycle_is_a_warning_and_the_groups_still_resolve() {
    let mut definitions = default_definitions();
    definitions[HighlightGroup::Error as usize].link = Some(HighlightGroup::Warning);
    definitions[HighlightGroup::Warning as usize].link = Some(HighlightGroup::Error);
    let (theme, warnings) = theme(&definitions);
    assert!(
        warnings.iter().any(|w| w.contains("link cycle")),
        "{warnings:?}"
    );
    assert_eq!(theme.style(HighlightGroup::Warning).fg, Some(Color::Yellow));
}

#[test]
fn borders_fall_back_to_the_default_then_to_the_surface() {
    let mut warnings = Vec::new();
    let mut borders = [None; BorderSurface::COUNT];
    borders[BorderSurface::Modal as usize] = Some(BorderType::Double);
    let theme = Theme::new(&default_definitions(), None, borders, "> ", &mut warnings);
    assert_eq!(theme.border_type(BorderSurface::Modal), BorderType::Double);
    assert_eq!(theme.border_type(BorderSurface::Pane), BorderType::Plain);
    assert_eq!(
        theme.border_type(BorderSurface::Composer),
        BorderType::Rounded
    );
    assert_eq!(theme.selection_marker(), "> ");

    let theme = Theme::new(
        &default_definitions(),
        Some(BorderType::Thick),
        [None; BorderSurface::COUNT],
        "> ",
        &mut warnings,
    );
    assert_eq!(theme.border_type(BorderSurface::Pane), BorderType::Thick);
    assert_eq!(
        theme.border_type(BorderSurface::Composer),
        BorderType::Thick
    );
}
