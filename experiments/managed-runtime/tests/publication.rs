use serde_json::json;
use tempfile::TempDir;
use tessera_review::{
    git::{Capture, Worktree},
    store::{Harness, Store},
};

fn setup() -> (
    TempDir,
    Store,
    tessera_review::store::Task,
    tessera_review::store::Revision,
) {
    let temporary = TempDir::new().unwrap();
    let store = Store::open(&temporary.path().join("state")).unwrap();
    let worktree = Worktree {
        path: temporary.path().to_path_buf(),
        common_dir: temporary.path().join("git"),
        branch: "task/example".into(),
        head: "a".repeat(40),
    };
    let task = store
        .create("Example", &worktree, "main", &"b".repeat(40))
        .unwrap();
    let capture = Capture {
        patch: b"diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-old\n+new\n".to_vec(),
        sha256: "hash".into(),
        head: worktree.head,
        untracked_count: 0,
    };
    let revision = store.capture(&task, &capture).unwrap();
    (temporary, store, task, revision)
}

#[test]
fn intent_is_immutable_across_restart_and_guide_or_inbox_changes_are_rejected() {
    let (temp, mut store, _, revision) = setup();
    let inbox = temp.path().join("inbox");
    let first = store.prepare_preview(&revision.id, &inbox, None).unwrap();
    assert_eq!(first.state, "pending");
    assert_eq!(first.request["agent_host"], "tessera-preview");
    assert!(
        serde_json::to_value(&first)
            .unwrap()
            .get("request")
            .is_none()
    );
    assert!(
        store
            .prepare_preview(&revision.id, &inbox, Some(json!({"title":"Changed"})))
            .is_err()
    );
    assert!(
        store
            .prepare_preview(&revision.id, &temp.path().join("another"), None)
            .is_err()
    );
    drop(store);
    let mut store = Store::open(&temp.path().join("state")).unwrap();
    assert_eq!(
        store
            .prepare_preview(&revision.id, &inbox, None)
            .unwrap()
            .request,
        first.request
    );
}

#[test]
fn confirmed_message_id_anchors_later_revisions_and_completed_tasks_do_not_publish() {
    let (temp, mut store, task, revision) = setup();
    let inbox = temp.path().join("inbox");
    store.prepare_preview(&revision.id, &inbox, None).unwrap();
    assert!(
        store
            .confirm_preview(&revision.id, &json!({"message_id":null}))
            .is_err()
    );
    store
        .confirm_preview(
            &revision.id,
            &json!({"message_id":"msg_first","thread_id":"msg_thread"}),
        )
        .unwrap();
    let captured = Capture {
        patch: b"next patch".to_vec(),
        sha256: "next".into(),
        head: "c".repeat(40),
        untracked_count: 0,
    };
    let next = store.capture(&task, &captured).unwrap();
    assert_eq!(
        store
            .prepare_preview(&next.id, &inbox, None)
            .unwrap()
            .request["reply_to"],
        "msg_first"
    );
    store.state(&task.id, "completed").unwrap();
    assert!(store.prepare_preview(&next.id, &inbox, None).is_err());
    assert_eq!(
        store.preview(&revision.id).unwrap().unwrap().state,
        "confirmed"
    );
}

#[test]
fn one_active_agent_session_cannot_own_two_tasks() {
    let (temp, mut store, task, _) = setup();
    let second = Worktree {
        path: temp.path().join("second"),
        common_dir: temp.path().join("git"),
        branch: "task/second".into(),
        head: "a".repeat(40),
    };
    let other = store
        .create("Second", &second, "main", &"b".repeat(40))
        .unwrap();
    store
        .assign(&task.id, Harness::Codex, "same-session", false)
        .unwrap();
    assert!(
        store
            .assign(&other.id, Harness::Codex, "same-session", false)
            .is_err()
    );
    store.state(&task.id, "completed").unwrap();
    store
        .assign(&other.id, Harness::Codex, "same-session", false)
        .unwrap();
    assert!(store.state(&task.id, "active").is_err());
    store.unassign(&task.id).unwrap();
    assert_eq!(store.state(&task.id, "active").unwrap().session_id, None);
}

#[test]
fn confirmed_receipt_identity_is_immutable() {
    let (temp, mut store, _, revision) = setup();
    store
        .prepare_preview(&revision.id, &temp.path().join("inbox"), None)
        .unwrap();
    let receipt = json!({"message_id":"msg_first","thread_id":"msg_thread","replayed":false});
    store.confirm_preview(&revision.id, &receipt).unwrap();
    assert!(
        store
            .confirm_preview(
                &revision.id,
                &json!({"message_id":"msg_other","thread_id":"msg_thread"})
            )
            .is_err()
    );
    let stored = store
        .confirm_preview(
            &revision.id,
            &json!({"message_id":"msg_first","thread_id":"msg_thread","replayed":true}),
        )
        .unwrap();
    assert_eq!(stored.receipt, Some(receipt));
}

#[test]
fn schema_one_records_survive_migration() {
    let (temp, store, task, revision) = setup();
    drop(store);
    let database = rusqlite::Connection::open(temp.path().join("state/registry.sqlite3")).unwrap();
    database.execute_batch("DROP TABLE preview_publications; DROP INDEX active_session_assignment; PRAGMA user_version=1;").unwrap();
    drop(database);
    let mut store = Store::open(&temp.path().join("state")).unwrap();
    assert_eq!(store.get(&task.id).unwrap().base_oid, task.base_oid);
    assert!(!store.export(&revision.id).unwrap().is_empty());
    assert_eq!(
        store
            .prepare_preview(&revision.id, &temp.path().join("inbox"), None)
            .unwrap()
            .state,
        "pending"
    );
}
