use super::*;
use std::time::Instant;
use tgrs_core::open_chat::OpenChatMessageStore;

fn sample_td_message(i: i64) -> tdlib_rs::types::Message {
    tdlib_rs::types::Message {
        id: i,
        sender_id: MessageSender::User(tdlib_rs::types::MessageSenderUser { user_id: 42 }),
        receiver_id: None,
        chat_id: 100,
        sending_state: None,
        scheduling_state: None,
        is_outgoing: false,
        is_pinned: false,
        is_from_offline: false,
        can_be_saved: true,
        has_timestamped_media: false,
        is_channel_post: false,
        is_paid_star_suggested_post: false,
        is_paid_gram_suggested_post: false,
        contains_unread_mention: false,
        contains_unread_poll_votes: false,
        date: 1_700_000_000 + i as i32,
        edit_date: 0,
        forward_info: None,
        import_info: None,
        interaction_info: None,
        unread_reactions: Vec::new(),
        fact_check: None,
        suggested_post_info: None,
        reply_to: None,
        topic_id: None,
        self_destruct_type: None,
        self_destruct_in: 0.0,
        auto_delete_in: 0.0,
        via_bot_user_id: 0,
        guest_bot_caller_id: None,
        sender_business_bot_user_id: 0,
        sender_boost_count: 0,
        sender_tag: String::new(),
        paid_message_star_count: 0,
        author_signature: String::new(),
        media_album_id: 0,
        effect_id: 0,
        restriction_info: None,
        summary_language_code: String::new(),
        content: MessageContent::MessageText(tdlib_rs::types::MessageText {
            text: FormattedText {
                text: format!(
                    "Hello from Telegram benchmark message #{i} - checking wire serialization, model conversion, and store ingestion"
                ),
                entities: Vec::new(),
            },
            link_preview: None,
            link_preview_options: None,
        }),
        ephemeral_content: None,
        reply_markup: None,
    }
}

#[test]
#[ignore = "performance benchmark; run with cargo test -p tgrs-tdlib --release -- bench_tdlib_pipeline --ignored --nocapture"]
fn bench_tdlib_pipeline() {
    const N: usize = 1_000;
    let msgs: Vec<tdlib_rs::types::Message> = (1..=N as i64).map(sample_td_message).collect();

    // 1. JSON FFI encode (what crosses libtdjson boundary)
    let t0 = Instant::now();
    let encoded: Vec<Vec<u8>> = msgs
        .iter()
        .map(|m| serde_json::to_vec(m).unwrap())
        .collect();
    let encode_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let total_bytes: usize = encoded.iter().map(Vec::len).sum();

    // 2. JSON FFI decode (what arrives from libtdjson)
    let t1 = Instant::now();
    let decoded: Vec<tdlib_rs::types::Message> = encoded
        .iter()
        .map(|b| serde_json::from_slice(b).unwrap())
        .collect();
    let decode_ms = t1.elapsed().as_secs_f64() * 1000.0;

    // 3. Model conversion (TDLib Message -> MessageEntry)
    let t2 = Instant::now();
    let entries: Vec<MessageEntry> = decoded.iter().map(message_entry_from_td).collect();
    let convert_ms = t2.elapsed().as_secs_f64() * 1000.0;

    // 4. OpenChat insertion
    let t3 = Instant::now();
    let mut open = OpenChatMessageStore::new();
    open.insert_messages(entries);
    let store_ms = t3.elapsed().as_secs_f64() * 1000.0;
    assert!(!open.is_empty());

    println!(
        "BENCH tdlib-rs ({N} msgs): avg_wire_bytes={} encode={encode_ms:.3}ms decode={decode_ms:.3}ms convert={convert_ms:.3}ms store={store_ms:.3}ms total={:.3}ms",
        total_bytes / N,
        encode_ms + decode_ms + convert_ms + store_ms
    );
}

#[test]
fn a_waveform_is_the_base64_of_its_bits() {
    let waveform = |base64| voice_sound(base64).map(|sound| sound.waveform);
    assert_eq!(waveform("H3w="), Some(vec![31, 0, 31]));
    assert_eq!(waveform(""), None);
    assert_eq!(waveform("no base64"), None);
}

/// Regression: a song had its title for the name of its file, so it was saved without an
/// extension.
#[test]
fn a_song_keeps_the_name_of_its_file_beside_its_title() {
    let audio = serde_json::json!({
        "@type": "messageAudio",
        "audio": {
            "duration": 192,
            "title": "Title",
            "performer": "Performer",
            "file_name": "01.flac",
            "mime_type": "audio/flac",
            "external_album_covers": [],
            "audio": {
                "id": 1,
                "size": 2048,
                "expected_size": 2048,
                "local": {
                    "path": "",
                    "can_be_downloaded": true,
                    "can_be_deleted": false,
                    "is_downloading_active": false,
                    "is_downloading_completed": false,
                    "download_offset": 0,
                    "downloaded_prefix_size": 0,
                    "downloaded_size": 0
                },
                "remote": {
                    "id": "",
                    "unique_id": "",
                    "is_uploading_active": false,
                    "is_uploading_completed": true,
                    "uploaded_size": 2048
                }
            }
        },
        "caption": { "text": "", "entities": [] }
    });
    let message = tdlib_rs::types::Message {
        content: serde_json::from_value(audio).unwrap(),
        ..sample_td_message(1)
    };
    let entry = message_entry_from_td(&message);
    let media = entry.media().unwrap();
    assert_eq!(media.name(), "Performer – Title");
    assert_eq!(media.suggested_file_name(), "01.flac");
}

#[test]
fn a_voice_message_says_whether_someone_has_played_it() {
    let unheard = |content| {
        let message = tdlib_rs::types::Message {
            content,
            ..sample_td_message(1)
        };
        message_entry_from_td(&message).is_unheard()
    };
    for played in [false, true] {
        let voice = tdlib_rs::types::MessageVoiceNote {
            is_listened: played,
            ..Default::default()
        };
        let round = tdlib_rs::types::MessageVideoNote {
            video_note: tdlib_rs::types::VideoNote {
                duration: 1,
                waveform: String::new(),
                length: 240,
                minithumbnail: None,
                thumbnail: None,
                speech_recognition_result: None,
                video: Default::default(),
            },
            is_viewed: played,
            is_secret: false,
        };
        assert_eq!(unheard(MessageContent::MessageVoiceNote(voice)), !played);
        assert_eq!(unheard(MessageContent::MessageVideoNote(round)), !played);
    }
    assert!(!unheard(sample_td_message(1).content));
}
