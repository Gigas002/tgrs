use super::*;
use grammers_mtsender::RpcError;

#[test]
fn proxy_to_url_formats_socks5_http_and_mtproto() {
    assert_eq!(
        proxy_to_url(&Proxy {
            server: "127.0.0.1".into(),
            port: 1080,
            kind: ProxyKind::Socks5 {
                username: "user@name".into(),
                password: "p:w/d".into(),
            },
        }),
        "socks5://user%40name:p%3Aw%2Fd@127.0.0.1:1080"
    );
    assert_eq!(
        proxy_to_url(&Proxy {
            server: "proxy.example.com".into(),
            port: 8080,
            kind: ProxyKind::Http {
                username: String::new(),
                password: String::new(),
                http_only: false,
            },
        }),
        "http://proxy.example.com:8080"
    );
    assert_eq!(
        proxy_to_url(&Proxy {
            server: "::1".into(),
            port: 443,
            kind: ProxyKind::Mtproto {
                secret: "dd0123456789abcdef0123456789abcdef".into(),
            },
        }),
        "mtproto://dd0123456789abcdef0123456789abcdef@[::1]:443"
    );
}

#[test]
fn map_invocation_error_preserves_flood_wait_value() {
    let err = map_invocation_error(InvocationError::Rpc(RpcError {
        code: 420,
        name: "FLOOD_WAIT".into(),
        value: Some(42),
        caused_by: None,
    }));
    assert_eq!(err.code, 420);
    assert_eq!(err.message, "FLOOD_WAIT_42");
}

#[tokio::test]
async fn engine_session_adapter_persists_encrypted_auth_key() {
    let db = EngineDb::memory();
    let enc_key = Zeroizing::new("super-secret-keychain-key".to_owned());
    let adapter = EngineSessionAdapter::new(db.clone(), enc_key.clone(), true);

    // Test DC 2 endpoint is seeded to official test DC.
    let dc2 = adapter.dc_option(2).unwrap().unwrap();
    assert_eq!(
        dc2.ipv4,
        SocketAddrV4::new(Ipv4Addr::new(149, 154, 167, 40), 443)
    );

    // Saving a DcOption with auth_key persists it encrypted into EngineDb.
    let mut updated = dc2;
    updated.auth_key = Some([0xAB; 256]);
    adapter.set_dc_option(&updated).await.unwrap();

    let loaded = db.load_auth_key(2, &enc_key).await.unwrap().unwrap();
    assert_eq!(loaded.as_slice(), &[0xAB; 256]);
    // Wrong encryption key must fail decryption.
    assert!(db.load_auth_key(2, "wrong-key").await.is_err());
}

#[test]
fn tl_user_and_message_conversions_preserve_flags() {
    let tl_user = tl_user(42);
    let u = user_from_tl(&tl_user);
    assert_eq!(u.id, 42);
    assert_eq!(u.full_name(), "Alice Liddell");
    assert!(u.status.is_online());
    assert_eq!(u.active_usernames, vec!["alice"]);
}

#[test]
fn outgoing_dm_and_photo_media_register_files_and_sender() {
    let params = ClientParams {
        backend: tgrs_core::client::BackendKind::Grammers,
        api_id: 1,
        api_hash: "test-hash".into(),
        database_dir: std::path::PathBuf::from("/tmp/tgrs-test-unused"),
        database_encryption_key: String::new(),
        use_file_database: true,
        use_chat_info_database: true,
        use_message_database: true,
        use_test_dc: true,
        system_language_code: "en".into(),
        device_model: "Linux".into(),
        system_version: "Linux".into(),
        application_version: "0.3.0".into(),
        proxy: None,
    };
    let transport = GrammersTransport::new(params, EngineDb::memory());
    transport.set_my_user_id(777);

    let base_msg = |id: i32, out: bool, media: Option<tl::enums::MessageMedia>| {
        tl::enums::Message::Message(tl::types::Message {
            out,
            mentioned: false,
            media_unread: false,
            silent: false,
            post: false,
            from_scheduled: false,
            legacy: false,
            edit_hide: false,
            pinned: false,
            noforwards: false,
            invert_media: false,
            offline: false,
            video_processing_pending: false,
            paid_suggested_post_stars: false,
            paid_suggested_post_ton: false,
            id,
            from_id: None,
            from_boosts_applied: None,
            from_rank: None,
            peer_id: tl::enums::Peer::User(tl::types::PeerUser { user_id: 999 }),
            saved_peer_id: None,
            fwd_from: None,
            via_bot_id: None,
            via_business_bot_id: None,
            guestchat_via_from: None,
            reply_to: None,
            date: 1_700_000_000,
            message: "hello photo".into(),
            media,
            reply_markup: None,
            entities: None,
            views: None,
            forwards: None,
            replies: None,
            edit_date: None,
            post_author: None,
            grouped_id: None,
            reactions: None,
            restriction_reason: None,
            ttl_period: None,
            quick_reply_shortcut_id: None,
            effect: None,
            factcheck: None,
            report_delivery_until_date: None,
            paid_message_stars: None,
            suggested_post: None,
            schedule_repeat_period: None,
            summary_from_language: None,
            rich_message: None,
        })
    };

    // Outgoing DM without from_id must belong to my_user_id (777), not friend (999).
    let (cid, outgoing) =
        message_from_tl(&base_msg(1, true, None), None, Some(&transport)).expect("parsed outgoing");
    assert_eq!(cid, 999);
    assert_eq!(outgoing.sender(), TdMessageSender::User(777));

    // Incoming DM without from_id belongs to friend (999).
    let (_, incoming) = message_from_tl(&base_msg(2, false, None), None, Some(&transport))
        .expect("parsed incoming");
    assert_eq!(incoming.sender(), TdMessageSender::User(999));

    // Photo media with stripped thumb registers full + thumb file_ids and decodes valid JPEG.
    let photo_media = tl::enums::MessageMedia::Photo(tl::types::MessageMediaPhoto {
        spoiler: false,
        live_photo: false,
        photo: Some(tl::enums::Photo::Photo(tl::types::Photo {
            has_stickers: false,
            id: 5555,
            access_hash: 1234,
            file_reference: vec![1, 2, 3],
            date: 1_700_000_000,
            sizes: vec![
                tl::enums::PhotoSize::PhotoStrippedSize(tl::types::PhotoStrippedSize {
                    r#type: "i".into(),
                    bytes: vec![0x01, 20, 30, 0xaa, 0xbb],
                }),
                tl::enums::PhotoSize::Size(tl::types::PhotoSize {
                    r#type: "m".into(),
                    w: 320,
                    h: 240,
                    size: 12_000,
                }),
                tl::enums::PhotoSize::Size(tl::types::PhotoSize {
                    r#type: "y".into(),
                    w: 1280,
                    h: 960,
                    size: 95_000,
                }),
            ],
            video_sizes: None,
            dc_id: 2,
        })),
        ttl_seconds: None,
        video: None,
    });

    let (_, with_photo) = message_from_tl(
        &base_msg(3, true, Some(photo_media)),
        None,
        Some(&transport),
    )
    .expect("parsed photo");
    assert_eq!(with_photo.sender(), TdMessageSender::User(777));
    assert_eq!(with_photo.caption().as_deref(), Some("hello photo"));
    let media = with_photo.media().expect("has media");
    assert_eq!(media.kind, MediaKind::Photo);
    assert_eq!(media.width, 1280);
    assert_eq!(media.height, 960);
    let mini_b64 = media.minithumbnail.as_deref().expect("has minithumbnail");
    let mini_jpeg = STANDARD.decode(mini_b64).expect("valid base64");
    assert_eq!(&mini_jpeg[..3], &[0xff, 0xd8, 0xff]);
    assert_eq!(&mini_jpeg[mini_jpeg.len() - 2..], &[0xff, 0xd9]);
    let thumb = media.thumbnail.as_ref().expect("has thumbnail");
    assert!(
        transport
            .peers
            .lock()
            .unwrap()
            .files
            .contains_key(&media.file.id)
    );
    assert!(
        transport
            .peers
            .lock()
            .unwrap()
            .files
            .contains_key(&thumb.id)
    );
}

pub(super) fn tl_user(id: i64) -> tl::types::User {
    tl::types::User {
        is_self: true,
        contact: false,
        mutual_contact: false,
        deleted: false,
        bot: false,
        bot_chat_history: false,
        bot_nochats: false,
        verified: false,
        restricted: false,
        min: false,
        bot_inline_geo: false,
        support: false,
        scam: false,
        apply_min_photo: false,
        fake: false,
        bot_attach_menu: false,
        premium: false,
        attach_menu_enabled: false,
        bot_can_edit: false,
        close_friend: false,
        stories_hidden: false,
        stories_unavailable: false,
        contact_require_premium: false,
        bot_business: false,
        bot_has_main_app: false,
        bot_forum_view: false,
        bot_forum_can_manage_topics: false,
        bot_can_manage_bots: false,
        bot_guestchat: false,
        bot_guard: false,
        bot_forum_sidebar: false,
        id,
        access_hash: Some(99),
        first_name: Some("Alice".into()),
        last_name: Some("Liddell".into()),
        username: Some("alice".into()),
        phone: Some("+15550001".into()),
        photo: None,
        status: Some(tl::enums::UserStatus::Online(tl::types::UserStatusOnline {
            expires: 1700000000,
        })),
        bot_info_version: None,
        restriction_reason: None,
        bot_inline_placeholder: None,
        lang_code: None,
        emoji_status: None,
        usernames: None,
        stories_max_id: None,
        color: None,
        profile_color: None,
        bot_active_users: None,
        bot_verification_icon: None,
        send_paid_messages_stars: None,
        linked_community_id: None,
    }
}

pub(super) fn offline_transport() -> GrammersTransport {
    let params = ClientParams {
        backend: tgrs_core::client::BackendKind::Grammers,
        api_id: 1,
        api_hash: "test-hash".into(),
        database_dir: std::path::PathBuf::from("/tmp/tgrs-test-unused"),
        database_encryption_key: String::new(),
        use_file_database: true,
        use_chat_info_database: true,
        use_message_database: true,
        use_test_dc: true,
        system_language_code: "en".into(),
        device_model: "Linux".into(),
        system_version: "Linux".into(),
        application_version: "0.3.0".into(),
        proxy: None,
    };
    let transport = GrammersTransport::new(params, EngineDb::memory());
    transport.set_my_user_id(777);
    transport
}

/// A message with a text and nothing else, to change from.
pub(super) fn tl_message(id: i32, peer: tl::enums::Peer) -> tl::types::Message {
    tl::types::Message {
        out: false,
        mentioned: false,
        media_unread: false,
        silent: false,
        post: false,
        from_scheduled: false,
        legacy: false,
        edit_hide: false,
        pinned: false,
        noforwards: false,
        invert_media: false,
        offline: false,
        video_processing_pending: false,
        paid_suggested_post_stars: false,
        paid_suggested_post_ton: false,
        id,
        from_id: None,
        from_boosts_applied: None,
        from_rank: None,
        peer_id: peer,
        saved_peer_id: None,
        fwd_from: None,
        via_bot_id: None,
        via_business_bot_id: None,
        guestchat_via_from: None,
        reply_to: None,
        date: 1_700_000_000,
        message: "hello".into(),
        media: None,
        reply_markup: None,
        entities: None,
        views: None,
        forwards: None,
        replies: None,
        edit_date: None,
        post_author: None,
        grouped_id: None,
        reactions: None,
        restriction_reason: None,
        ttl_period: None,
        quick_reply_shortcut_id: None,
        effect: None,
        factcheck: None,
        report_delivery_until_date: None,
        paid_message_stars: None,
        suggested_post: None,
        schedule_repeat_period: None,
        summary_from_language: None,
        rich_message: None,
    }
}

fn tl_photo() -> tl::enums::Photo {
    tl::enums::Photo::Photo(tl::types::Photo {
        has_stickers: false,
        id: 5555,
        access_hash: 1234,
        file_reference: vec![1, 2, 3],
        date: 1_700_000_000,
        sizes: vec![
            tl::enums::PhotoSize::PhotoStrippedSize(tl::types::PhotoStrippedSize {
                r#type: "i".into(),
                bytes: vec![0x01, 20, 30, 0xaa, 0xbb],
            }),
            tl::enums::PhotoSize::Size(tl::types::PhotoSize {
                r#type: "y".into(),
                w: 1280,
                h: 960,
                size: 95_000,
            }),
        ],
        video_sizes: None,
        dc_id: 2,
    })
}

fn tl_document() -> tl::enums::Document {
    tl::enums::Document::Document(tl::types::Document {
        id: 6666,
        access_hash: 1234,
        file_reference: vec![1, 2, 3],
        date: 1_700_000_000,
        mime_type: "video/mp4".into(),
        size: 95_000,
        thumbs: None,
        video_thumbs: None,
        dc_id: 2,
        attributes: Vec::new(),
    })
}

#[test]
fn self_destructing_media_is_a_text_and_never_a_file() {
    // Regression: `ttl_seconds` was ignored, so tgrs showed, downloaded and kept such media.
    const VIEW_ONCE: i32 = 0x7fff_ffff;
    let photo = |photo, ttl_seconds| {
        tl::enums::MessageMedia::Photo(tl::types::MessageMediaPhoto {
            spoiler: false,
            live_photo: false,
            photo,
            ttl_seconds,
            video: None,
        })
    };
    let document = |document, video, round, voice| {
        tl::enums::MessageMedia::Document(tl::types::MessageMediaDocument {
            nopremium: false,
            spoiler: false,
            video,
            round,
            voice,
            document,
            alt_documents: None,
            video_cover: None,
            video_timestamp: None,
            ttl_seconds: Some(VIEW_ONCE),
        })
    };
    let file = || Some(tl_document());
    let cases = [
        (photo(Some(tl_photo()), Some(10)), "Self-destructing photo:"),
        (
            document(file(), true, false, false),
            "Self-destructing video:",
        ),
        (
            document(file(), true, true, false),
            "Self-destructing video message:",
        ),
        (
            document(file(), false, false, true),
            "Self-destructing voice message:",
        ),
        (
            document(file(), false, false, false),
            "Self-destructing file:",
        ),
        (photo(None, Some(10)), "Self-destructed media"),
        (document(None, true, false, false), "Self-destructed media"),
    ];
    let transport = offline_transport();
    let peer = || tl::enums::Peer::User(tl::types::PeerUser { user_id: 999 });
    let convert = |media| {
        let message = tl::types::Message {
            media: Some(media),
            ..tl_message(1, peer())
        };
        let message = tl::enums::Message::Message(message);
        message_from_tl(&message, None, Some(&transport)).unwrap().1
    };
    for (media, label) in cases {
        let entry = convert(media);
        assert_eq!(entry.media(), None, "{label}");
        assert_eq!(entry.content_type(), &MessageContentType::Other);
        assert!(!entry.can_be_forwarded(), "{label}");
        let text = entry.message_content_to_string();
        assert!(text.starts_with(label), "{text}");
        assert!(text.ends_with("\nhello"), "the caption stays: {text}");
    }
    assert!(transport.peers.lock().unwrap().files.is_empty());

    assert!(convert(photo(Some(tl_photo()), None)).media().is_some());
    assert!(!transport.peers.lock().unwrap().files.is_empty());
}

#[test]
fn an_auto_delete_timer_sets_when_a_message_expires() {
    let peer = || tl::enums::Peer::User(tl::types::PeerUser { user_id: 999 });
    let expires_at = |ttl_period| {
        let message = tl::types::Message {
            ttl_period,
            ..tl_message(1, peer())
        };
        let message = tl::enums::Message::Message(message);
        message_from_tl(&message, None, None)
            .unwrap()
            .1
            .expires_at()
    };
    assert_eq!(expires_at(None), None);
    assert_eq!(expires_at(Some(86_400)), Some(1_700_086_400));
    assert_eq!(expires_at(Some(i32::MAX)), Some(i32::MAX));
}

#[test]
#[ignore = "performance benchmark; run with cargo test -p tgrs-engine --release --all-features -- bench_grammers_pipeline --ignored --nocapture"]
fn bench_grammers_pipeline() {
    use grammers_tl_types::{Deserializable, Serializable};
    use std::time::Instant;
    use tgrs_core::open_chat::OpenChatMessageStore;

    const N: usize = 1_000;
    let msgs: Vec<tl::enums::Message> = (1..=N as i32)
        .map(|i| {
            tl::enums::Message::Message(tl::types::Message {
                out: false,
                mentioned: false,
                media_unread: false,
                silent: false,
                post: false,
                from_scheduled: false,
                legacy: false,
                edit_hide: false,
                pinned: false,
                noforwards: false,
                invert_media: false,
                offline: false,
                video_processing_pending: false,
                paid_suggested_post_stars: false,
                paid_suggested_post_ton: false,
                id: i,
                from_id: Some(tl::enums::Peer::User(tl::types::PeerUser { user_id: 42 })),
                from_boosts_applied: None,
                from_rank: None,
                peer_id: tl::enums::Peer::User(tl::types::PeerUser { user_id: 100 }),
                saved_peer_id: None,
                fwd_from: None,
                via_bot_id: None,
                via_business_bot_id: None,
                guestchat_via_from: None,
                reply_to: None,
                date: 1_700_000_000 + i,
                message: format!(
                    "Hello from Telegram benchmark message #{i} - checking wire serialization, model conversion, and store ingestion"
                ),
                media: None,
                reply_markup: None,
                entities: None,
                views: None,
                forwards: None,
                replies: None,
                edit_date: None,
                post_author: None,
                grouped_id: None,
                reactions: None,
                restriction_reason: None,
                ttl_period: None,
                quick_reply_shortcut_id: None,
                effect: None,
                factcheck: None,
                report_delivery_until_date: None,
                paid_message_stars: None,
                suggested_post: None,
                schedule_repeat_period: None,
                summary_from_language: None,
                rich_message: None,
            })
        })
        .collect();

    // 1. Binary TL encode
    let t0 = Instant::now();
    let encoded: Vec<Vec<u8>> = msgs.iter().map(Serializable::to_bytes).collect();
    let encode_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let total_bytes: usize = encoded.iter().map(Vec::len).sum();

    // 2. Binary TL decode
    let t1 = Instant::now();
    let decoded: Vec<tl::enums::Message> = encoded
        .iter()
        .map(|b| tl::enums::Message::from_bytes(b).unwrap())
        .collect();
    let decode_ms = t1.elapsed().as_secs_f64() * 1000.0;

    // 3. Model conversion (TL Message -> MessageEntry)
    let t2 = Instant::now();
    let entries: Vec<MessageEntry> = decoded
        .iter()
        .filter_map(|m| message_from_tl(m, Some(100), None).map(|(_, e)| e))
        .collect();
    let convert_ms = t2.elapsed().as_secs_f64() * 1000.0;

    // 4. OpenChat insertion
    let t3 = Instant::now();
    let mut open = OpenChatMessageStore::new();
    open.insert_messages(entries);
    let store_ms = t3.elapsed().as_secs_f64() * 1000.0;
    assert!(!open.is_empty());

    println!(
        "BENCH grammers ({N} msgs): avg_wire_bytes={} encode={encode_ms:.3}ms decode={decode_ms:.3}ms convert={convert_ms:.3}ms store={store_ms:.3}ms total={:.3}ms",
        total_bytes / N,
        encode_ms + decode_ms + convert_ms + store_ms
    );
}

#[test]
fn privacy_rules_from_tl_parses_audience_exceptions_and_other_rules() {
    let parsed = privacy_rules_from_tl(&[
        tl::enums::PrivacyRule::PrivacyValueDisallowUsers(tl::types::PrivacyValueDisallowUsers {
            users: vec![10, 20],
        }),
        tl::enums::PrivacyRule::PrivacyValueAllowUsers(tl::types::PrivacyValueAllowUsers {
            users: vec![30],
        }),
        tl::enums::PrivacyRule::PrivacyValueAllowChatParticipants(
            tl::types::PrivacyValueAllowChatParticipants { chats: vec![500] },
        ),
        tl::enums::PrivacyRule::PrivacyValueDisallowChatParticipants(
            tl::types::PrivacyValueDisallowChatParticipants { chats: vec![600] },
        ),
        tl::enums::PrivacyRule::PrivacyValueAllowPremium,
        tl::enums::PrivacyRule::PrivacyValueDisallowBots,
        tl::enums::PrivacyRule::PrivacyValueAllowContacts,
    ]);
    assert_eq!(parsed.audience, Audience::Contacts);
    assert_eq!(parsed.never_users, vec![10, 20]);
    assert_eq!(parsed.always_users, vec![30]);
    assert_eq!(parsed.always_chats, vec![500]);
    assert_eq!(parsed.never_chats, vec![600]);
    assert_eq!(
        parsed.other,
        vec![
            OtherPrivacyRule::AllowPremiumUsers,
            OtherPrivacyRule::RestrictBots,
        ]
    );

    let nobody = privacy_rules_from_tl(&[tl::enums::PrivacyRule::PrivacyValueDisallowAll]);
    assert_eq!(nobody.audience, Audience::Nobody);
}

#[test]
fn privacy_rules_to_tl_preserves_nobody_and_exceptions_with_cached_hashes() {
    let transport = offline_transport();
    let mut peer = tl_user(10);
    peer.is_self = false;
    transport.remember_users(&[tl::enums::User::User(peer)]);

    let rules = PrivacyRules {
        audience: Audience::Nobody,
        always_users: vec![10],
        always_chats: vec![-1_000_000_000_500],
        never_users: vec![777],
        never_chats: vec![-600],
        other: vec![
            OtherPrivacyRule::AllowBots,
            OtherPrivacyRule::RestrictContacts,
            OtherPrivacyRule::AllowPremiumUsers,
        ],
    };
    let encoded = privacy_rules_to_tl(&rules, |uid| transport.resolve_input_user(uid));
    assert!(
        !encoded
            .iter()
            .any(|r| matches!(r, tl::enums::InputPrivacyRule::InputPrivacyValueAllowAll)),
        "Nobody must never serialize as AllowAll: {encoded:?}"
    );
    assert!(matches!(
        encoded.last(),
        Some(tl::enums::InputPrivacyRule::InputPrivacyValueDisallowAll)
    ));
    // User 777 is `me` (from offline_transport), so it resolves to UserSelf.
    assert!(matches!(
        &encoded[0],
        tl::enums::InputPrivacyRule::InputPrivacyValueDisallowUsers(u)
            if u.users == vec![tl::enums::InputUser::UserSelf]
    ));
    // Chat -600 resolves to positive raw chat id 600.
    assert!(matches!(
        &encoded[1],
        tl::enums::InputPrivacyRule::InputPrivacyValueDisallowChatParticipants(c)
            if c.chats == vec![600]
    ));
    // User 10 has cached access_hash 99.
    assert!(matches!(
        &encoded[2],
        tl::enums::InputPrivacyRule::InputPrivacyValueAllowUsers(u)
            if u.users == vec![tl::enums::InputUser::User(tl::types::InputUser {
                user_id: 10,
                access_hash: 99,
            })]
    ));
    // Channel -1000000000500 resolves to raw channel id 500.
    assert!(matches!(
        &encoded[3],
        tl::enums::InputPrivacyRule::InputPrivacyValueAllowChatParticipants(c)
            if c.chats == vec![500]
    ));
}

#[test]
fn report_step_conversion_and_option_decoding_handle_all_steps() {
    let choose = report_step_from_tl(tl::enums::ReportResult::ChooseOption(
        tl::types::ReportResultChooseOption {
            title: "Why report?".into(),
            options: vec![tl::enums::MessageReportOption::Option(
                tl::types::MessageReportOption {
                    text: "Spam".into(),
                    option: vec![0x01, 0x02, 0x03],
                },
            )],
        },
    ));
    let encoded_id = match choose {
        ReportStep::ChooseOption { title, options } => {
            assert_eq!(title, "Why report?");
            assert_eq!(options.len(), 1);
            assert_eq!(options[0].text, "Spam");
            options[0].id.clone()
        }
        other => panic!("expected ChooseOption, got {other:?}"),
    };
    assert_eq!(decode_report_option(&encoded_id).unwrap(), vec![1, 2, 3]);
    assert!(decode_report_option("").unwrap().is_empty());
    assert_eq!(
        decode_report_option("!!!not-base64!!!").unwrap_err().code,
        400
    );

    let comment = report_step_from_tl(tl::enums::ReportResult::AddComment(
        tl::types::ReportResultAddComment {
            optional: true,
            option: vec![0xaa, 0xbb],
        },
    ));
    assert_eq!(
        comment,
        ReportStep::WriteText {
            option_id: STANDARD.encode([0xaa, 0xbb]),
            optional: true,
        }
    );
    assert_eq!(
        report_step_from_tl(tl::enums::ReportResult::Reported),
        ReportStep::Done
    );
    assert!(is_report_needs_messages_error(&ClientError::new(
        400,
        "MESSAGE_IDS_EMPTY"
    )));
}

#[test]
fn leave_target_distinguishes_channels_basic_groups_and_private_chats() {
    let ch = tl::enums::InputChannel::Channel(tl::types::InputChannel {
        channel_id: 42,
        access_hash: 7,
    });
    assert_eq!(
        leave_target(-1_000_000_000_042, Some(ch.clone())),
        LeaveTarget::Channel(ch)
    );
    assert_eq!(leave_target(-555, None), LeaveTarget::BasicGroup(555));
    assert_eq!(leave_target(999, None), LeaveTarget::PrivateChat);
}

#[test]
fn sent_code_type_routes_email_setup_and_email_code_challenges() {
    let setup = tl::enums::auth::SentCodeType::SetUpEmailRequired(
        tl::types::auth::SentCodeTypeSetUpEmailRequired {
            apple_signin_allowed: false,
            google_signin_allowed: false,
        },
    );
    assert_eq!(
        auth_challenge_for_sent_code(&setup),
        (AuthChallenge::NeedEmailAddress, Some(EmailAuthKind::Setup))
    );

    let email = tl::enums::auth::SentCodeType::EmailCode(tl::types::auth::SentCodeTypeEmailCode {
        apple_signin_allowed: false,
        google_signin_allowed: false,
        email_pattern: "a***@example.com".into(),
        length: 6,
        reset_available_period: None,
        reset_pending_date: None,
    });
    assert_eq!(
        auth_challenge_for_sent_code(&email),
        (AuthChallenge::NeedEmailCode, Some(EmailAuthKind::LoginCode))
    );

    let app = tl::enums::auth::SentCodeType::App(tl::types::auth::SentCodeTypeApp { length: 5 });
    assert_eq!(
        auth_challenge_for_sent_code(&app),
        (AuthChallenge::NeedCode, None)
    );
}

#[test]
fn format_tl_entities_matches_tdlib_styles_and_utf16_emoji_offsets() {
    let text = "Hi 🦀 bold italic strike secret link @alice";
    // "Hi " = 3 u16, "🦀" = 2 u16, " " = 1 u16 -> "bold" at u16 6..10
    let entities: Vec<tl::enums::MessageEntity> = vec![
        tl::types::MessageEntityBold {
            offset: 6,
            length: 4,
        }
        .into(),
        tl::types::MessageEntityItalic {
            offset: 11,
            length: 6,
        }
        .into(),
        tl::types::MessageEntityStrike {
            offset: 18,
            length: 6,
        }
        .into(),
        tl::types::MessageEntitySpoiler {
            offset: 25,
            length: 6,
        }
        .into(),
        tl::types::MessageEntityTextUrl {
            offset: 32,
            length: 4,
            url: "https://example.com".into(),
        }
        .into(),
        tl::types::MessageEntityMention {
            offset: 37,
            length: 6,
        }
        .into(),
    ];

    let lines = format_tl_entities(text, Some(&entities));
    assert_eq!(lines.len(), 1);
    let spans = &lines[0];
    assert!(
        spans
            .iter()
            .any(|s| s.text == "bold" && s.style == TextStyle::BOLD)
    );
    assert!(
        spans
            .iter()
            .any(|s| s.text == "italic" && s.style == TextStyle::ITALIC)
    );
    assert!(
        spans
            .iter()
            .any(|s| s.text == "strike" && s.style == TextStyle::STRIKETHROUGH)
    );
    assert!(
        spans
            .iter()
            .any(|s| s.text == "secret" && s.style == TextStyle::SPOILER)
    );
    assert!(spans.iter().any(|s| {
        s.text == "link"
            && s.style == TextStyle::LINK
            && s.url.as_deref() == Some("https://example.com")
    }));
    assert!(
        spans
            .iter()
            .any(|s| s.text == "@alice" && s.style == TextStyle::MENTION)
    );
}

#[test]
fn parse_outgoing_markdown_and_format_roundtrip() {
    let (plain, entities) =
        parse_outgoing_markdown("Hello **🦀** __em__ `code` [site](https://t.me) ||shh||");
    assert_eq!(plain, "Hello 🦀 em code site shh");
    let entities = entities.expect("expected entities");
    let lines = format_tl_entities(&plain, Some(&entities));
    let spans = &lines[0];
    assert!(
        spans
            .iter()
            .any(|s| s.text == "🦀" && s.style == TextStyle::BOLD)
    );
    assert!(
        spans
            .iter()
            .any(|s| s.text == "em" && s.style == TextStyle::ITALIC)
    );
    assert!(
        spans
            .iter()
            .any(|s| s.text == "code" && s.style == TextStyle::CODE)
    );
    assert!(spans.iter().any(|s| {
        s.text == "site" && s.style == TextStyle::LINK && s.url.as_deref() == Some("https://t.me")
    }));
    assert!(
        spans
            .iter()
            .any(|s| s.text == "shh" && s.style == TextStyle::SPOILER)
    );
}

#[test]
fn mime_type_and_album_message_id_extraction() {
    assert_eq!(
        guess_mime_type(std::path::Path::new("pic.JPG")),
        "image/jpeg"
    );
    assert_eq!(
        guess_mime_type(std::path::Path::new("clip.mp4")),
        "video/mp4"
    );
    assert_eq!(
        guess_mime_type(std::path::Path::new("doc.pdf")),
        "application/pdf"
    );
    assert_eq!(
        guess_mime_type(std::path::Path::new("noext")),
        "application/octet-stream"
    );

    let updates = tl::enums::Updates::Updates(tl::types::Updates {
        updates: vec![
            tl::types::UpdateMessageId {
                id: 101,
                random_id: 1,
            }
            .into(),
            tl::types::UpdateMessageId {
                id: 102,
                random_id: 2,
            }
            .into(),
        ],
        users: vec![],
        chats: vec![],
        date: 0,
        seq: 0,
    });
    assert_eq!(
        extract_sent_message_ids(&updates, &[2, 1, 99]),
        vec![Some(102), Some(101), None]
    );
}

#[test]
fn birthday_basic_group_members_and_dialog_cursor_pagination() {
    let b_no_year: tl::enums::Birthday = tl::types::Birthday {
        day: 5,
        month: 9,
        year: None,
    }
    .into();
    assert_eq!(format_tl_birthday(&b_no_year), "05.09");
    let b_year: tl::enums::Birthday = tl::types::Birthday {
        day: 12,
        month: 3,
        year: Some(1995),
    }
    .into();
    assert_eq!(format_tl_birthday(&b_year), "12.03.1995");

    let participants = tl::enums::ChatParticipants::Participants(tl::types::ChatParticipants {
        chat_id: 1,
        participants: vec![
            tl::types::ChatParticipantCreator {
                user_id: 10,
                rank: None,
            }
            .into(),
            tl::types::ChatParticipantAdmin {
                user_id: 20,
                inviter_id: 10,
                date: 0,
                rank: None,
            }
            .into(),
            tl::types::ChatParticipant {
                user_id: 30,
                inviter_id: 10,
                date: 0,
                rank: None,
            }
            .into(),
        ],
        version: 1,
    });
    let members = basic_group_members_from_tl(&participants);
    assert_eq!(members.len(), 3);
    assert_eq!(members[0].user_id, 10);
    assert!(members[0].role.is_some());
    assert_eq!(members[1].user_id, 20);
    assert!(members[1].role.is_some());
    assert_eq!(members[2].user_id, 30);
    assert!(members[2].role.is_none());

    let msg = MessageEntry::plain(55, TdMessageSender::User(1), "hi", 1_700_000_000);
    let chat = ChatRecord {
        id: 42,
        title: "Alice".into(),
        peer: ChatPeerKind::Private { user_id: 42 },
        last_message: Some(msg),
        ..ChatRecord::default()
    };
    let slice_cursor = compute_next_dialog_cursor(true, std::slice::from_ref(&chat), |_| {
        tl::enums::InputPeer::Empty
    });
    assert!(!slice_cursor.exhausted);
    assert_eq!(slice_cursor.offset_date, 1_700_000_000);
    assert_eq!(slice_cursor.offset_id, 55);

    let done_cursor = compute_next_dialog_cursor(false, std::slice::from_ref(&chat), |_| {
        tl::enums::InputPeer::Empty
    });
    assert!(done_cursor.exhausted);
}

#[test]
fn reactions_custom_paid_and_chat_allowed_filter() {
    let raw = tl::enums::MessageReactions::Reactions(tl::types::MessageReactions {
        min: false,
        can_see_list: true,
        reactions_as_tags: false,
        results: vec![
            tl::types::ReactionCount {
                chosen_order: Some(0),
                reaction: tl::types::ReactionEmoji {
                    emoticon: "👍".into(),
                }
                .into(),
                count: 3,
            }
            .into(),
            tl::types::ReactionCount {
                chosen_order: Some(1),
                reaction: tl::types::ReactionCustomEmoji { document_id: 999 }.into(),
                count: 2,
            }
            .into(),
            tl::types::ReactionCount {
                chosen_order: None,
                reaction: tl::enums::Reaction::Paid,
                count: 5,
            }
            .into(),
        ],
        recent_reactions: None,
        top_reactors: None,
    });

    let decoded = reactions_from_tl(&raw);
    assert_eq!(decoded.len(), 3);
    assert_eq!(decoded[0].emoji, "👍");
    assert!(decoded[0].chosen);
    assert_eq!(decoded[1].emoji, tgrs_core::model::Reaction::CUSTOM);
    assert!(decoded[1].chosen);
    assert_eq!(decoded[2].emoji, "⭐");
    assert!(!decoded[2].chosen);

    // Regression: expired `mute_until` must not stay muted forever.
    let expired = tl::types::PeerNotifySettings {
        show_previews: None,
        silent: Some(false),
        mute_until: Some(1_000_000),
        ios_sound: None,
        android_sound: None,
        other_sound: None,
        stories_muted: None,
        stories_hide_sender: None,
        stories_ios_sound: None,
        stories_android_sound: None,
        stories_other_sound: None,
    };
    assert!(!is_muted(&expired));

    // Regression: huge PhotoSize dimensions and i32::MIN photo ids must not overflow/panic.
    let huge_sizes = vec![
        tl::enums::PhotoSize::Size(tl::types::PhotoSize {
            r#type: "a".into(),
            w: 50_000,
            h: 50_000,
            size: 100,
        }),
        tl::enums::PhotoSize::Size(tl::types::PhotoSize {
            r#type: "b".into(),
            w: 60_000,
            h: 60_000,
            size: 200,
        }),
    ];
    let (largest, _, _) = inspect_photo_sizes(&huge_sizes);
    assert_eq!(largest.unwrap().thumb_type, "b");
    let min_photo = tl::types::Photo {
        has_stickers: false,
        id: i64::from(i32::MIN),
        access_hash: 0,
        file_reference: Vec::new(),
        date: 0,
        sizes: huge_sizes,
        video_sizes: None,
        dc_id: 2,
    };
    let media = media_from_photo(&min_photo, 1, 1, None).unwrap();
    assert!(media.file.id >= 1);

    let chosen = chosen_reactions_from_tl(&raw);
    assert_eq!(
        chosen,
        vec![
            ReactionKind::Emoji("👍".into()),
            ReactionKind::CustomEmoji(999)
        ]
    );
    // Removing just "👍" preserves the custom emoji reaction!
    let remaining = merge_chosen_reactions(&chosen, &ReactionKind::Emoji("👍".into()), false);
    assert_eq!(remaining, vec![ReactionKind::CustomEmoji(999)]);

    assert!(
        filter_chat_reactions(vec!["👍".into()], Some(ChatAvailableReactions::None)).is_empty()
    );
    assert_eq!(
        filter_chat_reactions(
            vec!["👍".into(), "🔥".into()],
            Some(ChatAvailableReactions::Some(vec![ReactionKind::Emoji(
                "🔥".into()
            )]))
        ),
        vec!["🔥".to_owned()]
    );
}

#[test]
fn inline_result_maps_all_12_kinds_and_sticker_doc_extracts_metadata() {
    let cases = [
        ("article", InlineResultKind::Article),
        ("gif", InlineResultKind::Gif),
        ("mpeg4_gif", InlineResultKind::Gif),
        ("photo", InlineResultKind::Photo),
        ("video", InlineResultKind::Video),
        ("sticker", InlineResultKind::Sticker),
        ("file", InlineResultKind::Document),
        ("audio", InlineResultKind::Audio),
        ("voice", InlineResultKind::Voice),
        ("contact", InlineResultKind::Contact),
        ("geo", InlineResultKind::Location),
        ("venue", InlineResultKind::Venue),
        ("game", InlineResultKind::Game),
    ];
    for (raw_ty, expected) in cases {
        let res = inline_bot_result_from_tl(
            tl::types::BotInlineResult {
                id: "1".into(),
                r#type: raw_ty.into(),
                title: Some("t".into()),
                description: None,
                url: None,
                thumb: None,
                content: None,
                send_message: tl::types::BotInlineMessageText {
                    no_webpage: false,
                    invert_media: false,
                    message: "hi".into(),
                    entities: None,
                    reply_markup: None,
                }
                .into(),
            }
            .into(),
            100,
            None,
        );
        assert_eq!(res.kind, expected, "failed for {raw_ty}");
    }

    let sticker_doc = tl::types::Document {
        id: 777,
        access_hash: 888,
        file_reference: vec![9, 8, 7],
        date: 100,
        mime_type: "image/webp".into(),
        size: 2048,
        thumbs: None,
        video_thumbs: None,
        dc_id: 2,
        attributes: vec![
            tl::types::DocumentAttributeImageSize { w: 512, h: 512 }.into(),
            tl::types::DocumentAttributeSticker {
                mask: false,
                alt: "🎉".into(),
                stickerset: tl::enums::InputStickerSet::Empty,
                mask_coords: None,
            }
            .into(),
        ],
    };
    let animated = tl::types::Document {
        mime_type: "application/x-tgsticker".into(),
        ..sticker_doc.clone()
    };
    let entry = sticker_entry_from_doc(&animated, None);
    assert_eq!(entry.moving.unwrap().id, entry.file_id);
    assert!(entry.preview.is_none(), "it is no picture");
    let entry = sticker_entry_from_doc(&sticker_doc, None);
    assert!(entry.moving.is_none());
    assert_eq!(entry.id, 777);
    assert_eq!(entry.emoji, "🎉");
    assert_eq!((entry.width, entry.height), (512, 512));
    assert!(entry.preview.is_some());
}

fn sound(attribute: tl::types::DocumentAttributeAudio) -> tl::types::Document {
    let name = tl::types::DocumentAttributeFilename {
        file_name: "01.flac".into(),
    };
    tl::types::Document {
        id: 777,
        access_hash: 888,
        file_reference: vec![9, 8, 7],
        date: 100,
        mime_type: "audio/flac".into(),
        size: 2048,
        thumbs: None,
        video_thumbs: None,
        dc_id: 2,
        attributes: vec![attribute.into(), name.into()],
    }
}

/// Regression: its title was left out.
#[test]
fn a_song_has_the_title_it_is_tagged_with() {
    let song = sound(tl::types::DocumentAttributeAudio {
        voice: false,
        duration: 192,
        title: Some("Title".into()),
        performer: Some("Performer".into()),
        waveform: None,
    });
    let media = media_from_document(&song, 1, 2, None);
    assert_eq!(media.kind, MediaKind::Audio);
    assert_eq!(media.title(), "Performer – Title");
    assert_eq!(media.file_name, "01.flac");
}

#[test]
fn a_voice_message_has_its_waveform() {
    let voice = sound(tl::types::DocumentAttributeAudio {
        voice: true,
        duration: 12,
        title: None,
        performer: None,
        waveform: Some(vec![0x1f, 0x7c]),
    });
    let media = media_from_document(&voice, 1, 2, None);
    assert_eq!(media.kind, MediaKind::Voice);
    assert_eq!(media.waveform(), [31, 0, 31]);
}

#[test]
fn notification_settings_preserve_existing_fields_and_support_reset() {
    let existing = tl::types::PeerNotifySettings {
        show_previews: Some(false),
        silent: Some(true),
        mute_until: Some(i32::MAX),
        ios_sound: None,
        android_sound: None,
        other_sound: None,
        stories_muted: None,
        stories_hide_sender: None,
        stories_ios_sound: None,
        stories_android_sound: None,
        stories_other_sound: None,
    };
    let chat = chat_settings_from_tl(
        42,
        "Alice".into(),
        NotificationScope::PrivateChats,
        &existing,
        Some(false),
        None,
    );
    assert_eq!(chat.alerts, Some(false));
    assert_eq!(chat.preview, Some(false));
    assert_eq!(chat.mentions, Some(false));
    assert_eq!(chat.pinned_messages, None);

    // Changing preview preserves existing mute state; resetting alerts clears mute/silent.
    let keep_mute =
        build_updated_notify_settings(Some(&existing), NotificationOption::Preview, Some(true));
    assert_eq!(keep_mute.show_previews, Some(true));
    assert_eq!(keep_mute.mute_until, Some(i32::MAX));

    let reset_alerts =
        build_updated_notify_settings(Some(&existing), NotificationOption::Alerts, None);
    assert_eq!(reset_alerts.silent, None);
    assert_eq!(reset_alerts.mute_until, None);
    assert_eq!(reset_alerts.show_previews, Some(false));
}

#[test]
fn active_session_maps_device_kind_password_pending_and_blocked_channel_names() {
    assert_eq!(
        classify_session_device_kind("Android", "Pixel 9", "Telegram Android"),
        DeviceKind::Phone
    );
    assert_eq!(
        classify_session_device_kind("Linux", "Chrome 130", "Telegram Web"),
        DeviceKind::Browser
    );
    assert_eq!(
        classify_session_device_kind("Linux", "ThinkPad", "tgrs"),
        DeviceKind::Computer
    );

    let entry = session_entry_from_tl(tl::types::Authorization {
        current: false,
        official_app: true,
        password_pending: true,
        encrypted_requests_disabled: false,
        call_requests_disabled: false,
        unconfirmed: false,
        sim_bind_primary: false,
        hash: 123,
        device_model: "iPhone 16".into(),
        platform: "iOS".into(),
        system_version: "18.1".into(),
        api_id: 1,
        app_name: "Telegram iOS".into(),
        app_version: "11.0".into(),
        date_created: 1_700_000_000,
        date_active: 1_700_000_500,
        ip: "1.2.3.4".into(),
        country: "Germany".into(),
        region: "Berlin".into(),
    });
    assert!(entry.is_password_pending);
    assert_eq!(entry.device_kind, DeviceKind::Phone);
    assert_eq!(entry.location, "Berlin, Germany");
    assert_eq!(entry.device, "iPhone 16 · iOS 18.1");

    let ch: tl::enums::Chat = tl::types::Chat {
        creator: false,
        left: false,
        deactivated: false,
        call_active: false,
        call_not_empty: false,
        noforwards: false,
        id: 55,
        title: "Spam Group".into(),
        photo: tl::enums::ChatPhoto::Empty,
        participants_count: 10,
        date: 0,
        version: 1,
        migrated_to: None,
        admin_rights: None,
        default_banned_rights: None,
    }
    .into();
    let names = blocked_peer_names(&[], &[ch]);
    assert_eq!(names.get(&-55).map(String::as_str), Some("Spam Group"));
}

#[test]
fn file_download_connection_spreads_across_both_download_lanes() {
    assert_eq!(file_download_connection(0), FileConnection::Download(0));
    assert_eq!(file_download_connection(1), FileConnection::Download(1));
    assert_eq!(file_download_connection(2), FileConnection::Download(0));
    assert_eq!(file_download_connection(3), FileConnection::Download(1));
    assert_eq!(file_download_connection(-7), FileConnection::Download(1));
}

#[cfg(feature = "cdn")]
#[test]
fn parse_cdn_config_keys_groups_valid_pem_and_skips_invalid() {
    const PKCS1_PEM: &str = "\
-----BEGIN RSA PUBLIC KEY-----
MIIBCgKCAQEAzeFcQCp6DkDyKdM6t36hojo6ZKyHWimLcVzINfFlqkK34ZE47CX2
hN51wKu9OLc3MWIbzM/lc1HfJ5t1EkAYbHbrewrouf4RcCmvNwCh6EXTl3ed88Ei
MdanOBMD9sQQ5c5b7L+l+5dgQ8TaY06MYP8zJaBz20AHAKw1dCLUOowea59XpBof
l3y4Jb4wGYs0zItNRAYiVYXkT2/iNfoWMRf4cLOnvH35UH5T66zsmvy9oB6JejNQ
jviNFowoGVbMFzvXCaLXK7iwxMt7ZcX4CiTST6y5w/EJlp3n45/sqbpmmTD4uyDo
QVJlMMN6PSFzfm0cT1ourZ4Hf+6uIH5bqwIDAQAB
-----END RSA PUBLIC KEY-----
";
    const SPKI_PEM: &str = "\
-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAzeFcQCp6DkDyKdM6t36h
ojo6ZKyHWimLcVzINfFlqkK34ZE47CX2hN51wKu9OLc3MWIbzM/lc1HfJ5t1EkAY
bHbrewrouf4RcCmvNwCh6EXTl3ed88EiMdanOBMD9sQQ5c5b7L+l+5dgQ8TaY06M
YP8zJaBz20AHAKw1dCLUOowea59XpBofl3y4Jb4wGYs0zItNRAYiVYXkT2/iNfoW
MRf4cLOnvH35UH5T66zsmvy9oB6JejNQjviNFowoGVbMFzvXCaLXK7iwxMt7ZcX4
CiTST6y5w/EJlp3n45/sqbpmmTD4uyDoQVJlMMN6PSFzfm0cT1ourZ4Hf+6uIH5b
qwIDAQAB
-----END PUBLIC KEY-----
";

    let cfg = tl::types::CdnConfig {
        public_keys: vec![
            tl::types::CdnPublicKey {
                dc_id: 203,
                public_key: PKCS1_PEM.into(),
            }
            .into(),
            tl::types::CdnPublicKey {
                dc_id: 203,
                public_key: "not-a-valid-pem".into(),
            }
            .into(),
            tl::types::CdnPublicKey {
                dc_id: 205,
                public_key: SPKI_PEM.into(),
            }
            .into(),
        ],
    };
    let keys = parse_cdn_config_keys(cfg);
    assert_eq!(keys.get(&203).map(Vec::len), Some(1));
    assert_eq!(keys.get(&205).map(Vec::len), Some(1));
    assert_eq!(
        keys[&203][0].fingerprint(),
        keys[&205][0].fingerprint(),
        "PKCS#1 and SPKI encodings of the same RSA key must share a fingerprint"
    );
}

#[test]
fn counts_of_shared_media_are_told_apart_by_what_was_counted() {
    let counter = |filter, count| {
        let counter = tl::types::messages::SearchCounter {
            inexact: false,
            filter: media_filter(filter),
            count,
        };
        tl::enums::messages::SearchCounter::Counter(counter)
    };
    // Telegram may answer in another order, and not to everything
    let counters = vec![
        counter(SharedMediaFilter::Links, 7),
        counter(SharedMediaFilter::Photos, 12),
    ];
    let expected = [
        (SharedMediaFilter::Photos, 12),
        (SharedMediaFilter::Links, 7),
    ];
    assert_eq!(media_counts(counters), expected);
}

/// It also marks messages that mention the user, whatever is in them.
#[test]
fn a_voice_message_nobody_has_played_is_unheard() {
    let mut message = tl_message(7, tl::types::PeerUser { user_id: 9 }.into());
    message.media_unread = true;
    let is_unheard = |message: &tl::types::Message| {
        let message = message.clone().into();
        let (_, entry) = message_from_tl(&message, None, None).unwrap();
        entry.is_unheard()
    };
    assert!(!is_unheard(&message), "it is a text");
    let voice = sound(tl::types::DocumentAttributeAudio {
        voice: true,
        duration: 12,
        title: None,
        performer: None,
        waveform: None,
    });
    message.media = Some(
        tl::types::MessageMediaDocument {
            nopremium: false,
            spoiler: false,
            video: false,
            round: false,
            voice: true,
            document: Some(voice.into()),
            alt_documents: None,
            video_cover: None,
            video_timestamp: None,
            ttl_seconds: None,
        }
        .into(),
    );
    assert!(is_unheard(&message));
    message.media_unread = false;
    assert!(!is_unheard(&message));
}
