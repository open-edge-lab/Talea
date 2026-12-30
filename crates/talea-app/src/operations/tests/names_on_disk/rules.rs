//! Ciò che l'utente ha scritto nella configurazione vale anche se i nomi li scrive Talea.

use super::{Scene, names};

/// Tiene qui anche le pull request, non vuole i branch `wip/`, e vuole che spariscano quelli che nel remoto non ci sono
/// più.
#[tokio::test]
async fn the_rules_of_the_user_are_followed() {
    let scene = Scene::new().await;
    scene.set("old", &scene.reviewed);
    scene.set("topic", &scene.reviewed);
    scene.fetch().await;
    let add = |value: &str| scene.git(&["config", "--add", "remote.origin.fetch", value]);
    add("+refs/pull/*/head:refs/remotes/origin/pr/*");
    add("^refs/heads/wip/*");
    scene.git(&["config", "fetch.prune", "true"]);
    scene.bench().trust().await;
    let server = &scene.team.server;
    let request = ["update-ref", "refs/pull/7/head", &scene.strange];
    server.git("team.git", &request);
    scene.set("wip/a", &scene.newer);
    scene.set("topic", &scene.newer);
    scene.remove("old");
    for _ in 0..2 {
        scene.fetch().await;
        let expected = names([("pr/7", &scene.strange), ("topic", &scene.newer)]);
        assert_eq!(scene.shown().await, expected);
    }
}

/// Di un remoto l'utente riceve un branch solo.
#[tokio::test]
async fn only_the_chosen_branches_are_received() {
    let scene = Scene::new().await;
    let rule = "+refs/heads/main:refs/remotes/origin/main";
    scene.git(&["config", "remote.origin.fetch", rule]);
    scene.set("main", &scene.reviewed);
    scene.set("topic", &scene.newer);
    for _ in 0..2 {
        scene.fetch().await;
        assert_eq!(scene.team.known(), scene.reviewed);
        assert_eq!(scene.shown().await, names([]));
    }
}

/// Una regola che fa passare una pull request per il branch principale si vede, prima di collegarsi.
#[tokio::test]
async fn a_rule_that_deceives_is_shown_first() {
    let scene = Scene::new().await;
    scene.git(&["config", "--add", "remote.origin.fetch", "^refs/heads/main"]);
    let rule = "+refs/pull/6/head:refs/remotes/origin/main";
    scene.git(&["config", "--add", "remote.origin.fetch", rule]);
    let input = serde_json::json!({ "remote": null, "isAutomatic": false });
    let refused = scene.bench().try_call("remote.fetch", input).await;
    assert_eq!(
        refused.unwrap_err(),
        talea_core::ErrorCode::ProgramsNotTrusted
    );
}
