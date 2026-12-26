//! Frame-cost benchmarks on a synthetic store (no TDLib connection).
//! Run with `cargo test --release -p tgrs perf -- --ignored --nocapture`.

use std::{sync::Arc, time::Instant};

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};
use tgrs_app::{bridge::BackendEvent, session::Action as SessionAction};
use tgrs_core::model::{
    ChatPeerKind, ChatPosition, ChatRecord, MessageEntry, OrderedChat, TdChatList, TdMessageSender,
};

use super::create_test_app_context;
use crate::{
    app::{
        action::{Action, Modifiers},
        context::AppContext,
    },
    ui::{Tui, component_name::ComponentName},
};

const CHATS: i64 = 300;
const MESSAGES: i64 = 500;
const OPEN_CHAT: i64 = 1;

fn chat(id: i64, title: &str) -> ChatRecord {
    ChatRecord {
        id,
        peer: ChatPeerKind::Private { user_id: id },
        title: title.to_owned(),
        ..ChatRecord::default()
    }
}

fn populate(app_context: &AppContext) {
    let store = app_context.store();
    for id in 1..=CHATS {
        store
            .chats()
            .insert(id, chat(id, &format!("Synthetic chat {id}")));
        store.chats_index().insert(OrderedChat {
            chat_id: id,
            position: ChatPosition {
                list: TdChatList::Main,
                order: 10_000 - id,
                is_pinned: false,
            },
        });
    }
    store.set_open_chat_id_i64(OPEN_CHAT);
    let lorem = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod \
                 tempor incididunt ut labore et dolore magna aliqua. ";
    store
        .open_chat_messages()
        .insert_messages((1..=MESSAGES).map(|id| {
            let text = lorem.repeat(1 + (id % 5) as usize);
            let sender = TdMessageSender::User(1 + id % 3);
            MessageEntry::plain(id, sender, &text, 1_700_000_000 + id as i32 * 60)
        }));
}

/// What the run loop does when the store changed.
fn messages_came(app_context: &AppContext, tui: &mut Tui) {
    app_context.act(SessionAction::Backend(BackendEvent::StoreUpdated {
        sidebar: true,
        timeline: true,
    }));
    app_context.take_effects();
    tui.update(Action::SessionChanged);
}

fn frame_micros(f: impl FnMut()) -> f64 {
    let mut f = f;
    let rounds = 200;
    let start = Instant::now();
    for _ in 0..rounds {
        f();
    }
    start.elapsed().as_secs_f64() * 1e6 / f64::from(rounds)
}

#[test]
#[ignore = "benchmark"]
fn frame_cost() {
    let app_context = create_test_app_context();
    populate(&app_context);
    let mut tui = Tui::new(Arc::clone(&app_context));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    tui.register_action_handler(tx).unwrap();
    let mut terminal = Terminal::new(TestBackend::new(200, 60)).unwrap();
    let mut pump = |tui: &mut Tui| {
        while let Ok(action) = rx.try_recv() {
            tui.update(action);
        }
        if !app_context.take_effects().is_empty() {
            tui.update(Action::SessionChanged);
        }
    };
    messages_came(&app_context, &mut tui);
    tui.update(Action::FocusComponent(ComponentName::Prompt));
    pump(&mut tui);

    let mut draw = |tui: &mut Tui| {
        terminal
            .draw(|frame| tui.draw(frame, frame.area()).unwrap())
            .unwrap();
    };
    draw(&mut tui);

    let idle = frame_micros(|| draw(&mut tui));
    let keystroke = frame_micros(|| {
        tui.update(Action::Key(
            KeyCode::Char('a'),
            Modifiers::from(KeyModifiers::NONE),
        ));
        pump(&mut tui);
        draw(&mut tui);
    });
    tui.update(Action::FocusComponent(ComponentName::ChatList));
    tui.update(Action::ChatListSearch);
    pump(&mut tui);
    let search = frame_micros(|| {
        tui.update(Action::Key(
            KeyCode::Char('s'),
            Modifiers::from(KeyModifiers::NONE),
        ));
        pump(&mut tui);
        draw(&mut tui);
        tui.update(Action::Key(
            KeyCode::Backspace,
            Modifiers::from(KeyModifiers::NONE),
        ));
        pump(&mut tui);
        draw(&mut tui);
    }) / 2.0;
    let new_message = frame_micros(|| {
        messages_came(&app_context, &mut tui);
        pump(&mut tui);
        draw(&mut tui);
    });
    let store = Arc::clone(app_context.store());
    let snapshot = frame_micros(|| {
        std::hint::black_box(store.ordered_messages_snapshot());
    });
    let chat_list = frame_micros(|| {
        std::hint::black_box(store.chat_list());
    });
    let empty = Terminal::new(TestBackend::new(200, 60));
    let mut empty = empty.unwrap();
    let flush = frame_micros(|| {
        empty.draw(|_| {}).unwrap();
    });
    println!(
        "PERF snapshot={snapshot:.0}us store_chat_list={chat_list:.0}us empty_draw={flush:.0}us"
    );
    println!(
        "PERF idle_frame={idle:.0}us keystroke_frame={keystroke:.0}us \
         chat_search_key={search:.0}us chat_list_update={new_message:.0}us"
    );
}

/// Drawing is driven by changes: once settled, drawing again must neither
/// send actions nor ask for another frame, or the run loop never sleeps.
#[test]
fn a_steady_screen_is_quiet() {
    let app_context = create_test_app_context();
    populate(&app_context);
    let mut tui = Tui::new(Arc::clone(&app_context));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    tui.register_action_handler(tx).unwrap();
    let mut terminal = Terminal::new(TestBackend::new(160, 50)).unwrap();
    messages_came(&app_context, &mut tui);
    let screens = [
        vec![Action::SessionChanged],
        vec![Action::FocusComponent(ComponentName::Prompt)],
        vec![Action::Paste("a draft\nover\nlines".to_owned())],
        vec![Action::FocusComponent(ComponentName::Chat)],
        vec![Action::FocusComponent(ComponentName::ChatList)],
        vec![Action::ChatListSearch],
        vec![Action::ShowCommandGuide],
    ];
    for actions in screens {
        for action in actions {
            tui.update(action.clone());
        }
        // Settle: what the actions and the first frames ask for
        for _ in 0..10 {
            while let Ok(action) = rx.try_recv() {
                tui.update(action);
            }
            while let Ok(action) = app_context.action_rx().try_recv() {
                tui.update(action);
            }
            app_context.clear_render_flag();
            terminal
                .draw(|frame| tui.draw(frame, frame.area()).unwrap())
                .unwrap();
        }
        app_context.clear_render_flag();
        terminal
            .draw(|frame| tui.draw(frame, frame.area()).unwrap())
            .unwrap();
        let sent: Vec<Action> = std::iter::from_fn(|| rx.try_recv().ok())
            .chain(std::iter::from_fn(|| {
                app_context.action_rx().try_recv().ok()
            }))
            .collect();
        assert!(sent.is_empty(), "a steady frame sent {sent:?}");
        assert!(
            !app_context.needs_render(),
            "a steady frame asked for another"
        );
    }
}
