use tempfile::TempDir;
use tessera_review::{
    config::{Config, Permission, Profile},
    policy,
    store::Harness,
};

#[test]
fn strict_profile_cannot_silently_generate_a_baseline() {
    let mut config = Config::default();
    config.policy.profile = Profile::Strict;
    assert!(policy::render(&config, Harness::Codex).is_err());
    assert!(policy::render(&config, Harness::Opencode).is_err());
}

#[test]
fn opencode_candidate_contains_hard_denies_and_configurable_commit() {
    let mut config = Config::default();
    config.policy.commit = Permission::Ask;
    let artifact = policy::render(&config, Harness::Opencode).unwrap();
    assert!(!artifact.enforced);
    let value: serde_json::Value = serde_json::from_str(&artifact.content).unwrap();
    assert!(
        value["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|rule| rule["resource"] == "git commit *" && rule["effect"] == "ask")
    );
    assert!(
        value["policies"]
            .as_array()
            .unwrap()
            .iter()
            .any(|rule| rule["resource"] == "shell:git push *" && rule["effect"] == "deny")
    );
}

#[tokio::test]
async fn altered_artifacts_and_unavailable_checkers_fail_closed() {
    let mut config = Config::default();
    let temp = TempDir::new().unwrap();
    let file = temp.path().join("policy.rules");
    config.tools.opencode = temp.path().join("missing-opencode");
    std::fs::write(&file, "# changed policy").unwrap();
    assert!(
        policy::verify(&config, Harness::Codex, &file)
            .await
            .is_err()
    );
    std::fs::write(
        &file,
        policy::render(&config, Harness::Opencode).unwrap().content,
    )
    .unwrap();
    assert!(
        policy::verify(&config, Harness::Opencode, &file)
            .await
            .is_err()
    );
}

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_OPENCODE pointing to OpenCode 2.4.6; no model call"]
async fn native_opencode_checker_verifies_direct_resources_for_each_commit_mode() {
    let mut config = Config::default();
    config.tools.opencode = std::env::var_os("TESSERA_TEST_OPENCODE")
        .expect("Set TESSERA_TEST_OPENCODE")
        .into();
    let temp = TempDir::new().unwrap();
    let file = temp.path().join("generated.json");
    for permission in [Permission::Allow, Permission::Ask, Permission::Deny] {
        config.policy.commit = permission;
        std::fs::write(
            &file,
            policy::render(&config, Harness::Opencode).unwrap().content,
        )
        .unwrap();
        let result = policy::verify(&config, Harness::Opencode, &file)
            .await
            .unwrap();
        assert!(result.validated);
        assert!(!result.enforced);
        assert!(result.probes.len() >= 10);
    }
}

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_CODEX pointing to Codex 0.174.0; no model call"]
async fn native_codex_checker_verifies_direct_prefixes_for_each_commit_mode() {
    let mut config = Config::default();
    config.tools.codex = std::env::var_os("TESSERA_TEST_CODEX")
        .expect("Set TESSERA_TEST_CODEX")
        .into();
    let temp = TempDir::new().unwrap();
    let file = temp.path().join("generated.rules");
    for permission in [Permission::Allow, Permission::Ask, Permission::Deny] {
        config.policy.commit = permission;
        std::fs::write(
            &file,
            policy::render(&config, Harness::Codex).unwrap().content,
        )
        .unwrap();
        let result = policy::verify(&config, Harness::Codex, &file)
            .await
            .unwrap();
        assert!(result.validated);
        assert!(!result.enforced);
        assert!(result.probes.len() >= 10);
    }
}
