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
