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

/// Regression: the demo didn't tell the store with whom the open chat is.
#[tokio::test]
async fn the_other_side_of_an_open_chat_is_known() {
    let online = |store: Arc<Store>| store.open_chat_user_is_online();
    assert!(online(after(Vec::new()).await));
    let others = [CHAT_RUST, CHAT_ALICE].map(BackendCommand::OpenChat);
    assert!(online(after(others.to_vec()).await));
    assert!(!online(after(others[..1].to_vec()).await));
}

/// Regression: the demo told of the pinned messages and didn't keep them, so there was never a
/// strip of them.
#[tokio::test]
async fn the_pinned_messages_are_kept_for_the_strip() {
    let store = after(vec![BackendCommand::LoadPinnedMessages]).await;
    assert_eq!(store.open_chat_pinned_snapshot().len(), 1);
}
