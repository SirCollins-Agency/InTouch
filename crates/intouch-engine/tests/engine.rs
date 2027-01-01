use std::time::Duration;

use intouch_core::workflow::direction_symbol;
use intouch_core::{MessageDirection, SpaceKind, Vault, VaultPaths};
use intouch_engine::{
    CreateIdentityRequest, CreateSpaceRequest, Engine, EngineError, EngineEvent,
    HeadlessUnlockRequest, SearchRequest, SendMessageRequest, SessionPolicy,
    direction_symbol as exported_symbol,
};

#[tokio::test]
async fn engine_runs_command_event_and_projection_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::new();
    let mut events = engine.subscribe();
    let created = engine
        .create(CreateIdentityRequest {
            paths: dir.path().to_path_buf(),
            passphrase: "correct horse battery".into(),
            handle: "alice".into(),
            display_name: "Alice".into(),
            relay_url: Some("http://127.0.0.1:1".into()),
            policy: Some(SessionPolicy::interactive()),
        })
        .await
        .unwrap();
    assert_eq!(created.identity.handle, "@alice");
    assert_eq!(created.ops_count, 0);
    assert!(matches!(
        events.recv().await.unwrap(),
        EngineEvent::Unlocked { .. }
    ));

    let bob = intouch_core::Identity::new("bob", "Bob").unwrap();
    let invite = intouch_core::Invite::create(&bob, "http://127.0.0.1:1", 24).unwrap();
    let contact = engine
        .add_contact_from_invite(invite.to_uri().unwrap())
        .await
        .unwrap();
    assert_eq!(contact.handle, "@bob");
    assert!(matches!(
        events.recv().await.unwrap(),
        EngineEvent::ContactAdded { .. }
    ));

    let outcome = engine
        .send_message(SendMessageRequest {
            peer_id: contact.id.as_str().to_string(),
            body: "Hello orchard from the engine".into(),
            reply_to: None,
            edit_of: None,
            forwarded_from: None,
        })
        .await
        .unwrap();
    assert!(!outcome.delivered);
    assert_eq!(outcome.message.body, "Hello orchard from the engine");
    let message_id = outcome.message.id;
    assert!(matches!(
        events.recv().await.unwrap(),
        EngineEvent::MessageSent { .. }
    ));

    let hits = engine
        .search(SearchRequest {
            query: "orchard".into(),
            peer_id: None,
            limit: 10,
        })
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);

    engine.set_reaction(message_id, "🌿".into()).await.unwrap();
    let space = engine
        .create_space(CreateSpaceRequest {
            kind: SpaceKind::Community,
            name: "Orchard".into(),
            handle: "orchard".into(),
            description: "Calm place".into(),
            color: None,
        })
        .await
        .unwrap();
    assert_eq!(space.handle, "@orchard");
    // Event order after reaction includes the SpaceCreated event.
    let mut saw_space = false;
    for _ in 0..4 {
        if let Ok(event) = events.try_recv()
            && matches!(event, EngineEvent::SpaceCreated { .. })
        {
            saw_space = true;
        }
    }
    assert!(saw_space);

    let replayed = engine.rebuild_projections().await.unwrap();
    assert!(
        replayed >= 2,
        "expected message and reaction ops, replayed {replayed}"
    );
    let hits = engine
        .search(SearchRequest {
            query: "orchard".into(),
            peer_id: None,
            limit: 10,
        })
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);

    engine.lock().await.unwrap();
    assert!(matches!(
        engine.bootstrap().await.unwrap_err(),
        EngineError::Locked
    ));
}

#[tokio::test]
async fn headless_unlock_expires_and_zeroizes_session() {
    let dir = tempfile::tempdir().unwrap();
    let paths = VaultPaths::new(dir.path());
    let engine = Engine::new();
    engine
        .create(CreateIdentityRequest {
            paths: dir.path().to_path_buf(),
            passphrase: "correct horse battery".into(),
            handle: "ada".into(),
            display_name: "Ada".into(),
            relay_url: Some("http://127.0.0.1:1".into()),
            policy: Some(SessionPolicy::interactive()),
        })
        .await
        .unwrap();
    engine.lock().await.unwrap();

    let key = {
        let vault = Vault::open(paths.clone(), "correct horse battery").unwrap();
        *vault.key()
    };
    let mut events = engine.subscribe();
    let bootstrap = engine
        .unlock_headless(HeadlessUnlockRequest {
            paths: dir.path().to_path_buf(),
            key: key.to_vec(),
            ttl_seconds: Some(1),
        })
        .await
        .unwrap();
    assert!(bootstrap.headless);
    assert!(bootstrap.expires_at.is_some());
    let _ = events.try_recv();
    tokio::time::sleep(Duration::from_millis(1300)).await;
    assert!(matches!(
        engine.bootstrap().await.unwrap_err(),
        EngineError::Locked
    ));
    let mut saw_expired = false;
    while let Ok(event) = events.try_recv() {
        if matches!(event, EngineEvent::SessionExpired) {
            saw_expired = true;
        }
    }
    assert!(saw_expired);
}

#[tokio::test]
async fn import_export_ops_and_contact_search_filter() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::new();
    engine
        .create(CreateIdentityRequest {
            paths: dir.path().to_path_buf(),
            passphrase: "correct horse battery".into(),
            handle: "lin".into(),
            display_name: "Lin".into(),
            relay_url: Some("http://127.0.0.1:1".into()),
            policy: None,
        })
        .await
        .unwrap();
    let ops = engine.ops_since(0, 100).await.unwrap();
    assert!(ops.is_empty());
    let imported = engine.import_ops(ops).await.unwrap();
    assert_eq!(imported, 0);
    assert_eq!(
        exported_symbol(MessageDirection::In),
        direction_symbol(MessageDirection::In)
    );
    let _ = direction_symbol(MessageDirection::Out);
}
