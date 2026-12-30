use tokio::sync::mpsc::unbounded_channel;

use super::*;

/// The store once the demo has done all of `commands`.
async fn after(commands: Vec<BackendCommand>) -> Arc<Store> {
    let store = Arc::new(Store::default());
    let (tx, rx) = unbounded_channel();
    let (events, _shown) = unbounded_channel();
    for command in commands {
        tx.send(command).unwrap();
    }
    // The demo ends with the last sender
    drop(tx);
    run_demo_backend(store.clone(), rx, events).await;
    store
}

#[tokio::test]
async fn a_chosen_topic_is_open_and_has_messages() {
    let store = after(vec![
        BackendCommand::OpenChat(CHAT_RUST),
        BackendCommand::SelectTopic(Some(2)),
    ])
    .await;
    assert_eq!(store.open_topic_id(), Some(2));
    assert!(!store.open_chat_messages().is_empty());
}

#[tokio::test]
async fn a_reaction_is_under_its_message_until_it_is_taken_back() {
    let react = |emoji: &str, add| BackendCommand::SetReaction {
        chat_id: CHAT_ALICE,
        message_id: 2,
        emoji: emoji.to_owned(),
        add,
    };
    let open = BackendCommand::OpenChat(CHAT_ALICE);
    let store = after(vec![
        open,
        react("👍", true),
        react("👍", true),
        react("🔥", true),
        react("👍", false),
    ])
    .await;
    let messages = store.open_chat_messages();
    let left = messages.get_message(2);
    let left = left.map(|m| m.reactions().to_vec()).unwrap();
    let of = |r: &Reaction| (r.emoji.clone(), r.count, r.chosen);
    assert_eq!(
        left.iter().map(of).collect::<Vec<_>>(),
        [("🔥".to_owned(), 1, true)]
    );
}
