use tdlib_rs::types::UpdateMessageContentOpened;
use tgrs_core::model::{Media, MediaKind, MessageEntry, TdMessageSender};
use tokio::sync::mpsc::unbounded_channel;

use super::*;

#[tokio::test]
async fn a_voice_message_that_is_played_is_heard_everywhere() {
    let voice = Media {
        kind: MediaKind::Voice,
        ..Media::default()
    };
    let voice = MessageEntry::with_media(7, TdMessageSender::User(5), voice, 1_700_000_000);
    let voice = voice.with_unheard(true);
    let store = Store::default();
    store.upsert_chat(ChatRecord {
        id: 5,
        last_message: Some(voice.clone()),
        ..ChatRecord::default()
    });
    store.open_chat(5);
    store.open_chat_messages().insert_messages([voice]);

    let (auth, _states) = unbounded_channel();
    let (notify, mut notifications) = unbounded_channel();
    let opened = Update::MessageContentOpened(UpdateMessageContentOpened {
        chat_id: 5,
        message_id: 7,
    });
    apply(&store, opened, &auth, &notify, &mut Throttle::new()).await;

    let shown = store.open_chat_messages().get_message(7).unwrap();
    assert!(!shown.is_unheard());
    let chat = store.chats()[&5].clone();
    assert!(!chat.last_message.unwrap().is_unheard());
    let changed = notifications.try_recv().unwrap();
    assert_eq!(changed, Notification::OpenChatMessageChanged(7));
}
