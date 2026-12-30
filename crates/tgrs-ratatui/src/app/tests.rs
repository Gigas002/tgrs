use super::*;

fn test_app_context() -> Arc<AppContext> {
    AppContext::for_tests()
}

#[test]
fn needs_render_returns_false_initially() {
    let ctx = test_app_context();
    assert!(!ctx.needs_render());
}

#[test]
fn set_needs_render_sets_flag() {
    let ctx = test_app_context();
    ctx.set_needs_render(true);
    assert!(ctx.needs_render());
    ctx.set_needs_render(false);
    assert!(!ctx.needs_render());
}

#[test]
fn mark_dirty_sets_needs_render() {
    let ctx = test_app_context();
    ctx.mark_dirty();
    assert!(ctx.needs_render());
}

#[test]
fn mark_dirty_idempotent() {
    let ctx = test_app_context();
    ctx.mark_dirty();
    ctx.mark_dirty();
    assert!(ctx.needs_render());
}

#[test]
fn should_render_matches_needs_render() {
    let ctx = test_app_context();
    assert!(!ctx.should_render());
    ctx.mark_dirty();
    assert!(ctx.should_render());
}

#[test]
fn clear_render_flag_returns_previous_and_clears() {
    let ctx = test_app_context();
    assert!(!ctx.clear_render_flag());
    ctx.mark_dirty();
    assert!(ctx.clear_render_flag());
    assert!(!ctx.needs_render());
}

mod masked_input {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use crate::app::auth::read_masked;

    fn keys(text: &str) -> Vec<KeyEvent> {
        text.chars()
            .map(|c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE))
            .collect()
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    #[test]
    fn echoes_a_star_per_character() {
        let mut input = keys("pässwörd");
        input.push(key(KeyCode::Enter));
        let mut out = Vec::new();
        assert_eq!(read_masked(input, &mut out).as_deref(), Some("pässwörd"));
        assert_eq!(String::from_utf8(out).unwrap(), "********\r\n");
    }

    #[test]
    fn backspace_and_ctrl_u_edit_the_secret() {
        let mut input = keys("abc");
        input.push(key(KeyCode::Backspace));
        input.push(ctrl('u'));
        input.push(key(KeyCode::Backspace));
        input.extend(keys("xy"));
        input.push(key(KeyCode::Enter));
        input.extend(keys("ignored"));
        let mut out = Vec::new();
        assert_eq!(read_masked(input, &mut out).as_deref(), Some("xy"));
        let out = String::from_utf8(out).unwrap();
        assert!(!out.contains(['a', 'b', 'c', 'x', 'y']), "{out:?}");
    }

    #[test]
    fn ctrl_c_cancels() {
        let mut input = keys("secret");
        input.push(ctrl('c'));
        assert_eq!(read_masked(input, &mut Vec::new()), None);
    }
}

mod login {
    use tgrs_client::Login;

    use crate::app::auth::{parse_login, qr_code_text};

    #[test]
    fn qr_picks_the_qr_code_and_anything_else_is_a_phone_number() {
        assert_eq!(parse_login("qr"), Login::QrCode);
        assert_eq!(parse_login(" QR \n"), Login::QrCode);
        assert_eq!(
            parse_login(" +44 7700 900123 "),
            Login::PhoneNumber("+44 7700 900123".into())
        );
    }

    #[test]
    fn the_qr_code_is_square_with_a_quiet_zone() {
        let link = "tg://login?token=AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA";
        let plain = qr_code_text(link, false).unwrap();
        let lines: Vec<&str> = plain.lines().collect();
        let width = lines[0].chars().count();
        // Two module rows per line, a quiet zone of 4 modules on every side
        assert!(lines.len() * 2 >= width && lines.len() * 2 <= width + 1);
        assert!(lines[0].chars().all(|c| c == ' '), "{:?}", lines[0]);
        assert!(lines.iter().all(|line| line.chars().count() == width));

        let colored = qr_code_text(link, true).unwrap();
        assert_eq!(colored.lines().count(), lines.len());
        assert!(colored.lines().all(|line| line.starts_with("\x1b[30;107m")));
    }
}

#[test]
fn shifted_letters_match_their_bindings() {
    use crate::app::event::{Event, normalize_key};
    use crossterm::event::{KeyCode, KeyModifiers};
    // Terminals report `R` as Shift+R; keymaps name it `R` or `shift+r`
    let pressed = normalize_key(KeyCode::Char('R'), KeyModifiers::SHIFT);
    assert_eq!(pressed, (KeyCode::Char('R'), KeyModifiers::NONE));
    let pressed = Event::Key(pressed.0, pressed.1);
    assert_eq!("R".parse::<Event>().unwrap(), pressed);
    assert_eq!("shift+r".parse::<Event>().unwrap(), pressed);
    // Other keys keep Shift
    assert_eq!(
        normalize_key(KeyCode::Enter, KeyModifiers::SHIFT),
        (KeyCode::Enter, KeyModifiers::SHIFT)
    );
    assert_eq!(
        normalize_key(
            KeyCode::Char('x'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT
        ),
        (KeyCode::Char('X'), KeyModifiers::CONTROL)
    );

    let keymap = test_app_context().keymap_config().clone();
    let reply = keymap
        .get_map_of(Some(crate::ui::component_name::ComponentName::Chat))
        .get(&pressed);
    assert!(
        matches!(
            reply,
            Some(ActionBinding::Single {
                action: Action::SelectedMessage(crate::app::action::MessageCommand::Reply),
                ..
            })
        ),
        "{reply:?}"
    );
}

#[test]
fn leader_keys_close_the_menu_then_run() {
    use crate::app::event::Event;
    use crossterm::event::{KeyCode, KeyModifiers};
    let ctx = test_app_context();
    let sent = |ctx: &AppContext| {
        let mut rx = ctx.action_rx();
        std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>()
    };
    handle_leader_key(&ctx, &Event::Key(KeyCode::Char('1'), KeyModifiers::NONE)).unwrap();
    assert_eq!(
        sent(&ctx),
        vec![Action::HideLeaderMenu, Action::ToggleChatList]
    );
    // Unbound keys (and Esc) only close it
    handle_leader_key(&ctx, &Event::Key(KeyCode::Esc, KeyModifiers::NONE)).unwrap();
    assert_eq!(sent(&ctx), vec![Action::HideLeaderMenu]);
    // The arrows and Enter move through it and keep it open
    for (key, action) in [
        (KeyCode::Up, Action::LeaderMenuPrevious),
        (KeyCode::Down, Action::LeaderMenuNext),
        (KeyCode::Enter, Action::LeaderMenuConfirm),
    ] {
        handle_leader_key(&ctx, &Event::Key(key, KeyModifiers::NONE)).unwrap();
        assert_eq!(sent(&ctx), vec![action]);
    }
}

#[test]
fn space_opens_the_leader_menu_except_where_text_is_typed() {
    use crate::app::event::Event;
    use crate::ui::component_name::ComponentName;
    let ctx = test_app_context();
    let space: Event = "space".parse().unwrap();
    assert_eq!(space.to_string(), "Space");
    let binding = |component| match ctx.keymap_config().get_map_of(Some(component)).get(&space) {
        Some(ActionBinding::Single { action, .. }) => Some(action.clone()),
        _ => None,
    };
    for component in [ComponentName::Chat, ComponentName::ChatList] {
        assert_eq!(
            binding(component),
            Some(Action::ShowLeaderMenu),
            "{component}"
        );
    }
    for component in [ComponentName::Prompt, ComponentName::SearchOverlay] {
        assert_eq!(binding(component), None, "{component}");
    }
}

#[test]
fn shifted_symbols_like_bang_match_their_bindings() {
    use tgrs_core::model::ChatCommand;

    use crate::app::action::MessageCommand;
    use crate::app::event::{Event, normalize_key};
    use crate::ui::component_name::ComponentName;
    use crossterm::event::{KeyCode, KeyModifiers};
    // Terminals report `!` as Shift+!
    let (code, modifiers) = normalize_key(KeyCode::Char('!'), KeyModifiers::SHIFT);
    let pressed = Event::Key(code, modifiers);
    assert_eq!("!".parse::<Event>().unwrap(), pressed);

    let keymap = test_app_context().keymap_config().clone();
    let bound = |component| match keymap.get_map_of(Some(component)).get(&pressed) {
        Some(ActionBinding::Single { action, .. }) => Some(action.clone()),
        _ => None,
    };
    assert_eq!(
        bound(ComponentName::ChatList),
        Some(Action::SelectedChat(ChatCommand::Report))
    );
    assert_eq!(
        bound(ComponentName::Chat),
        Some(Action::SelectedMessage(MessageCommand::Report))
    );
}

#[test]
fn shift_k_and_shift_up_move_pinned_chats() {
    use crate::app::event::{Event, normalize_key};
    use crate::ui::component_name::ComponentName;
    use crossterm::event::{KeyCode, KeyModifiers};
    let keymap = test_app_context().keymap_config().clone();
    let bound = |component, code, modifiers| {
        let (code, modifiers) = normalize_key(code, modifiers);
        match keymap
            .get_map_of(Some(component))
            .get(&Event::Key(code, modifiers))
        {
            Some(ActionBinding::Single { action, .. }) => Some(action.clone()),
            _ => None,
        }
    };
    for list in [ComponentName::ChatList, ComponentName::ArchiveList] {
        let up = Some(Action::MovePinnedChat(true));
        let down = Some(Action::MovePinnedChat(false));
        assert_eq!(bound(list, KeyCode::Char('K'), KeyModifiers::SHIFT), up);
        assert_eq!(bound(list, KeyCode::Up, KeyModifiers::SHIFT), up);
        assert_eq!(bound(list, KeyCode::Char('J'), KeyModifiers::SHIFT), down);
        assert_eq!(bound(list, KeyCode::Down, KeyModifiers::SHIFT), down);
    }
}

/// Key sequences (`keys = ["w", "w"]`): the run loop reads the rest from its `Events`.
mod key_sequences {
    use std::time::Duration;

    use crossterm::event::{KeyCode, KeyModifiers};
    use tgrs_client::store::Store;

    use super::*;
    use crate::{
        config::{KeymapFile, keymap as keymap_file},
        settings::Keymap,
        ui::{clock::ManualClock, events::tests::ScriptedEvents},
    };

    fn context(clock: &Arc<ManualClock>) -> Arc<AppContext> {
        let mut settings = Settings::for_tests();
        let user: KeymapFile = toml::from_str(
            r#"
            [chat]
            keymap = [{ keys = ["w", "w"], command = "quit" }]
            "#,
        )
        .unwrap();
        settings.keymap = Keymap::resolve(&keymap_file::bundled(), Some(&user)).unwrap();
        let clock: Arc<ManualClock> = Arc::clone(clock);
        Arc::new(AppContext::with_clock(
            &settings,
            Arc::new(Store::default()),
            clock,
        ))
    }

    fn key(c: char) -> Event {
        Event::Key(KeyCode::Char(c), KeyModifiers::NONE)
    }

    fn sent(context: &AppContext) -> Vec<Action> {
        let mut rx = context.action_rx();
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    async fn press(context: &Arc<AppContext>, events: &mut ScriptedEvents, first: char) {
        let mut tui = Tui::new(Arc::clone(context));
        // The new screen focuses the chat list
        context.set_focused_component(Some(ComponentName::Chat));
        handle_tui_backend_one_event(Arc::clone(context), &mut tui, events, key(first))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn the_second_key_runs_the_command() {
        let clock = Arc::new(ManualClock::default());
        let context = context(&clock);
        let mut events =
            ScriptedEvents::new(Arc::clone(&clock), [(Duration::from_millis(500), key('w'))]);
        press(&context, &mut events, 'w').await;
        assert_eq!(sent(&context), [Action::Quit]);
    }

    #[tokio::test]
    async fn other_keys_are_dropped_until_one_completes_it() {
        let clock = Arc::new(ManualClock::default());
        let context = context(&clock);
        // 1.5 s is still "1 second" in whole seconds
        let mut events = ScriptedEvents::new(
            Arc::clone(&clock),
            [
                (Duration::from_millis(1500), key('x')),
                (Duration::ZERO, key('w')),
            ],
        );
        press(&context, &mut events, 'w').await;
        assert_eq!(sent(&context), [Action::Quit]);
    }

    #[tokio::test]
    async fn it_gives_up_at_the_first_key_after_two_seconds() {
        let clock = Arc::new(ManualClock::default());
        let context = context(&clock);
        let mut events = ScriptedEvents::new(
            Arc::clone(&clock),
            [
                (Duration::from_secs(2), key('x')),
                (Duration::ZERO, key('w')),
            ],
        );
        press(&context, &mut events, 'w').await;
        assert!(sent(&context).is_empty());
        assert_eq!(events.left(), 1, "the next key is left for the loop");
    }

    #[tokio::test]
    async fn eof_in_key_sequence_exits_without_hanging() {
        struct EofEvents {
            calls: usize,
        }
        impl Events for EofEvents {
            async fn next(&mut self) -> Option<Event> {
                self.calls += 1;
                None
            }
            fn try_next(&mut self) -> Option<Event> {
                None
            }
        }

        let clock = Arc::new(ManualClock::default());
        let context = context(&clock);
        let mut events = EofEvents { calls: 0 };
        let mut tui = Tui::new(Arc::clone(&context));
        context.set_focused_component(Some(ComponentName::Chat));
        let finished = tokio::time::timeout(
            Duration::from_millis(200),
            handle_tui_backend_one_event(Arc::clone(&context), &mut tui, &mut events, key('w')),
        )
        .await;
        assert!(
            finished.is_ok(),
            "EOF on event stream must terminate multi-key sequence wait"
        );
        assert_eq!(events.calls, 1);
        assert!(sent(&context).is_empty());
    }
}
