//! The theme: a style per [`HighlightGroup`] and a border shape per [`BorderSurface`].
//! Built-in defaults use the terminal's own colours (ANSI palette and default
//! foreground/background) plus text modifiers, so tgrs follows the terminal's theme; the
//! frontend lays `theme.toml`'s overrides over [`default_definitions`].

use ratatui::{
    style::{Color, Modifier, Style},
    symbols::border,
    widgets::BorderType,
};

use crate::tokens::groups::{BorderSurface, HighlightGroup};

/// What marks the selected row unless the theme says otherwise.
pub const DEFAULT_SELECTION_MARKER: &str = "▸ ";

/// The look: each highlight group's style, each surface's border and the selection marker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Theme {
    highlights: [ResolvedHighlight; HighlightGroup::COUNT],
    borders: [BorderType; BorderSurface::COUNT],
    selection_marker: String,
}

/// A group's style before inheritance: what it inherits from and what it sets on top.
#[derive(Clone, Copy, Debug, Default)]
pub struct HighlightDefinition {
    /// The group it inherits from.
    pub link: Option<HighlightGroup>,
    /// What it sets over the inherited style.
    pub style: Style,
    /// It clears the inherited foreground (`"none"`).
    pub clear_foreground: bool,
    /// It clears the inherited background (`"none"`).
    pub clear_background: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct ResolvedHighlight {
    style: Style,
    clear_background: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(
            &default_definitions(),
            None,
            [None; BorderSurface::COUNT],
            DEFAULT_SELECTION_MARKER,
            &mut Vec::new(),
        )
    }
}

impl Theme {
    /// The theme from `definitions` (the defaults with any overrides), the border shapes
    /// (`borders[surface]`, else `default_border`, else the surface's default) and the
    /// selection marker; link cycles are added to `warnings` and ignored.
    pub fn new(
        definitions: &[HighlightDefinition; HighlightGroup::COUNT],
        default_border: Option<BorderType>,
        borders: [Option<BorderType>; BorderSurface::COUNT],
        selection_marker: &str,
        warnings: &mut Vec<String>,
    ) -> Self {
        Self {
            highlights: resolve_definitions(definitions, warnings),
            borders: resolve_border_types(default_border, borders),
            selection_marker: selection_marker.to_owned(),
        }
    }

    /// The group's style.
    pub fn style(&self, group: HighlightGroup) -> Style {
        self.highlights[group as usize].style
    }

    /// `base` with the group's style on top.
    pub fn apply(&self, group: HighlightGroup, base: Style) -> Style {
        base.patch(self.style(group))
    }

    /// Whether the group explicitly clears the background (`"none"`), so it
    /// shouldn't paint over the cells below.
    pub fn background_is_cleared(&self, group: HighlightGroup) -> bool {
        self.highlights[group as usize].clear_background
    }

    /// The surface's border type.
    pub const fn border_type(&self, surface: BorderSurface) -> BorderType {
        self.borders[surface as usize]
    }

    /// The surface's border characters.
    pub fn border_set(&self, surface: BorderSurface) -> border::Set<'static> {
        self.border_type(surface).to_border_set()
    }

    /// The glyph before the selected row in lists and pickers.
    pub fn selection_marker(&self) -> &str {
        &self.selection_marker
    }
}

fn resolve_border_types(
    configured_default: Option<BorderType>,
    borders: [Option<BorderType>; BorderSurface::COUNT],
) -> [BorderType; BorderSurface::COUNT] {
    let default = configured_default.unwrap_or(BorderType::Plain);
    std::array::from_fn(|index| {
        let surface = BorderSurface::ALL[index];
        borders[index].unwrap_or_else(|| {
            if surface.rounded_by_default() {
                configured_default.unwrap_or(BorderType::Rounded)
            } else {
                default
            }
        })
    })
}

/// The built-in look: the terminal's own colours (ANSI palette, default foreground and
/// background) and text modifiers, so tgrs follows the terminal's theme.
pub fn default_definitions() -> [HighlightDefinition; HighlightGroup::COUNT] {
    use HighlightGroup as H;

    let mut definitions = [None; HighlightGroup::COUNT];
    let mut define = |group: H, link: Option<H>, style: Style| {
        let slot = &mut definitions[group as usize];
        assert!(slot.is_none(), "highlight group has one default definition");
        *slot = Some(HighlightDefinition {
            link,
            style,
            ..HighlightDefinition::default()
        });
    };
    let plain = Style::default;
    let fg = |color| Style::default().fg(color);
    let bold = |style: Style| style.add_modifier(Modifier::BOLD);

    // Common semantic groups
    define(H::Normal, None, plain().fg(Color::Reset).bg(Color::Reset));
    define(H::Strong, None, bold(plain()));
    define(H::Emphasis, None, plain().add_modifier(Modifier::ITALIC));
    define(H::Muted, None, plain().add_modifier(Modifier::DIM));
    for group in [H::Title, H::Heading] {
        define(group, Some(H::Strong), plain());
    }
    for group in [
        H::Decoration,
        H::Hint,
        H::Description,
        H::Shortcut,
        H::ChatTypeMarker,
        H::FieldLabel,
        H::SearchContext,
        H::Timestamp,
        H::Placeholder,
        H::Disabled,
        H::Loading,
        H::MessageSecondary,
        H::ChatPreview,
    ] {
        define(group, Some(H::Muted), plain());
    }
    define(
        H::Edited,
        Some(H::Muted),
        plain().add_modifier(Modifier::ITALIC),
    );
    define(
        H::Unavailable,
        Some(H::Muted),
        plain().add_modifier(Modifier::CROSSED_OUT),
    );

    // Titles and headers
    for group in [H::PaneTitle, H::ModalTitle, H::ComposerTitle] {
        define(group, Some(H::Title), plain());
    }
    define(H::HeaderTitle, Some(H::Title), fg(Color::Cyan));
    define(H::HeaderLabel, Some(H::Muted), plain());
    define(H::HeaderError, Some(H::Error), bold(plain()));
    define(H::HeaderWarning, Some(H::Warning), bold(plain()));

    // Messages
    define(H::MessageAuthor, Some(H::Strong), plain());
    define(
        H::SelfMessageAuthor,
        Some(H::MessageAuthor),
        fg(Color::Cyan),
    );
    define(H::MessageTimestamp, Some(H::Timestamp), plain());
    define(H::MessageBody, None, fg(Color::Reset));
    define(H::MarkdownQuote, None, fg(Color::DarkGray));
    define(H::MarkdownMarker, None, fg(Color::DarkGray));
    define(H::MessageAttachment, None, fg(Color::Cyan));
    define(H::InlineCode, None, fg(Color::Rgb(255, 165, 0)));
    define(
        H::MessageLink,
        None,
        fg(Color::Cyan).add_modifier(Modifier::UNDERLINED),
    );
    define(
        H::MentionSelf,
        None,
        fg(Color::Yellow).bg(Color::Rgb(92, 76, 35)),
    );
    define(
        H::MentionOther,
        None,
        fg(Color::Rgb(193, 206, 247)).bg(Color::Rgb(40, 50, 92)),
    );
    define(H::UnreadDivider, None, fg(Color::Rgb(237, 66, 69)));
    define(H::DateDivider, Some(H::Decoration), plain());
    define(
        H::BotBadge,
        Some(H::Normal),
        bold(plain().bg(Color::Rgb(88, 101, 242))),
    );
    define(H::ReadReceipt, None, fg(Color::Cyan));
    define(H::Reaction, None, fg(Color::Cyan));
    define(H::SelfReaction, None, fg(Color::Yellow));

    // Borders and selection
    define(H::Border, None, fg(Color::DarkGray));
    define(H::FocusBorder, None, fg(Color::Cyan));
    define(
        H::Selection,
        None,
        bold(fg(Color::Cyan)).remove_modifier(Modifier::DIM),
    );
    define(H::SelectionBorder, None, bold(fg(Color::Green)));
    define(H::PaneBorder, Some(H::Border), plain());
    define(H::FocusedPaneBorder, Some(H::FocusBorder), bold(plain()));
    define(H::ComposerBorder, Some(H::Border), plain());
    define(H::ActiveComposerBorder, Some(H::FocusBorder), bold(plain()));
    define(H::ModalBorder, Some(H::FocusBorder), bold(plain()));
    define(H::ComposerPickerBorder, Some(H::FocusBorder), plain());
    define(H::SelectedRow, Some(H::Selection), plain());
    define(H::SelectionMarker, Some(H::Selection), plain());
    define(H::ActiveField, None, bold(fg(Color::Cyan)));
    define(H::ActiveTab, Some(H::Selection), plain());
    define(H::MessageSelectedBorder, Some(H::SelectionBorder), plain());
    define(H::ReplyTargetBorder, None, bold(fg(Color::Yellow)));
    define(H::ScrollbarThumb, None, fg(Color::Rgb(170, 170, 170)));
    define(
        H::ScrollbarTrack,
        Some(H::ScrollbarThumb),
        plain().add_modifier(Modifier::DIM),
    );

    // States and navigation
    define(H::UnreadNotice, None, bold(fg(Color::Cyan)));
    define(H::Editing, None, fg(Color::Yellow));
    define(H::PresenceOnline, None, fg(Color::Green));
    define(
        H::PresenceOffline,
        Some(H::Normal),
        plain().add_modifier(Modifier::DIM),
    );
    define(H::NavigationActive, None, bold(fg(Color::Green)));
    define(H::NavigationMentioned, None, fg(Color::Rgb(255, 165, 0)));
    define(H::NavigationUnread, None, fg(Color::Reset));
    define(H::MentionBadge, None, fg(Color::Rgb(255, 165, 0)));
    define(H::NotificationBadge, None, fg(Color::Reset));
    define(H::MutedChat, Some(H::Muted), plain());
    define(H::PinnedBadge, None, bold(fg(Color::Yellow)));
    define(H::Error, None, fg(Color::Red));
    define(H::Warning, None, fg(Color::Yellow));
    define(H::Success, None, fg(Color::Green));
    define(H::Info, None, fg(Color::Cyan));

    definitions[H::Selection as usize]
        .as_mut()
        .expect("selection highlight is defined")
        .clear_background = true;

    definitions.map(|definition| definition.expect("every highlight group has a default"))
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ResolveState {
    Unvisited,
    Visiting,
    Resolved,
}

fn resolve_definitions(
    definitions: &[HighlightDefinition; HighlightGroup::COUNT],
    warnings: &mut Vec<String>,
) -> [ResolvedHighlight; HighlightGroup::COUNT] {
    let mut highlights = [ResolvedHighlight::default(); HighlightGroup::COUNT];
    let mut states = [ResolveState::Unvisited; HighlightGroup::COUNT];
    for &group in HighlightGroup::ALL {
        let _ = resolve_group(group, definitions, &mut highlights, &mut states, warnings);
    }
    highlights
}

fn resolve_group(
    group: HighlightGroup,
    definitions: &[HighlightDefinition; HighlightGroup::COUNT],
    highlights: &mut [ResolvedHighlight; HighlightGroup::COUNT],
    states: &mut [ResolveState; HighlightGroup::COUNT],
    warnings: &mut Vec<String>,
) -> Result<ResolvedHighlight, ()> {
    let index = group as usize;
    match states[index] {
        ResolveState::Resolved => return Ok(highlights[index]),
        ResolveState::Visiting => {
            warnings.push(format!(
                "[highlight.{}] link cycle detected; cyclic inheritance was ignored",
                group.name()
            ));
            return Err(());
        }
        ResolveState::Unvisited => {}
    }

    states[index] = ResolveState::Visiting;
    let definition = definitions[index];
    let inherited = match definition.link {
        Some(link) => match resolve_group(link, definitions, highlights, states, warnings) {
            Ok(highlight) => highlight,
            Err(()) => {
                highlights[index] = resolve_definition(ResolvedHighlight::default(), definition);
                states[index] = ResolveState::Resolved;
                return Err(());
            }
        },
        None => ResolvedHighlight::default(),
    };
    let resolved = resolve_definition(inherited, definition);
    highlights[index] = resolved;
    states[index] = ResolveState::Resolved;
    Ok(resolved)
}

fn resolve_definition(
    inherited: ResolvedHighlight,
    definition: HighlightDefinition,
) -> ResolvedHighlight {
    let mut resolved = ResolvedHighlight {
        style: inherited.style.patch(definition.style),
        ..inherited
    };
    if definition.style.bg.is_some() {
        resolved.clear_background = false;
    }
    if definition.clear_foreground {
        resolved.style.fg = None;
    }
    if definition.clear_background {
        resolved.style.bg = None;
        resolved.clear_background = true;
    }
    resolved
}

#[cfg(test)]
mod tests;
