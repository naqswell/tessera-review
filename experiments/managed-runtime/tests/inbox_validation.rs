use serde_json::json;
use tessera_review::inbox;

#[test]
fn browser_links_use_current_port_and_reject_invalid_receipts_or_versions() {
    let receipt =
        json!({"thread_id":"msg_example","url":"http://localhost:1234/#thread=msg_example"});
    let status = json!({"running":true,"version":"0.29.25","port":5678});
    assert_eq!(
        inbox::thread_url(&status, &receipt).unwrap(),
        "http://127.0.0.1:5678/#thread=msg_example"
    );
    for status in [
        json!({"running":false,"version":"0.29.25","port":5678}),
        json!({"running":true,"version":"0.30.0","port":5678}),
        json!({"running":true,"version":"0.29.25","port":0}),
        json!({"running":true,"version":"0.29.25","port":70000}),
    ] {
        assert!(inbox::thread_url(&status, &receipt).is_err());
    }
    assert!(inbox::thread_url(&status, &json!({"thread_id":"msg_../invalid"})).is_err());
}
