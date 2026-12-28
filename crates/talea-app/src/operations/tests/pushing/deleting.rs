//! Togliere un branch o un tag dal remoto, per tutti.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::{Team, commit, team};

/// Un branch del collega, che qui si conosce.
async fn with_topic() -> Team {
    let team = team().await;
    team.colleague
        .git(&["switch", "--quiet", "--create", "topic"]);
    commit(&team.colleague, "one.txt");
    commit(&team.colleague, "two.txt");
    team.colleague.git(&["push", "--quiet", "origin", "topic"]);
    team.fetch().await;
    team
}

const TOPIC: &str = "refs/heads/topic";
const KNOWN: &str = "refs/remotes/origin/topic";

async fn read(team: &Team) -> Value {
    let input = json!({ "remote": "origin", "name": "topic" });
    team.bench.call("push.read_deleted", input).await
}

async fn delete(team: &Team, seen: &Value) -> Value {
    let input = json!({ "remote": "origin", "name": "topic", "seen": seen["commit"] });
    team.bench.call("push.delete_branch", input).await
}

fn is_known(team: &Team) -> bool {
    !team.bench.test.git(&["for-each-ref", KNOWN]).is_empty()
}

#[tokio::test]
async fn a_branch_goes_away_for_everybody() {
    let team = with_topic().await;
    let bench = &team.bench;
    let seen = read(&team).await;
    // Chi lo elimina deve sapere che cosa si trova solo lì.
    assert_eq!(seen["onlyThere"]["total"], 2);
    assert_eq!(seen["onlyThere"]["commits"][0]["subject"], "Add two.txt");
    bench
        .test
        .git(&["branch", "--quiet", "--no-track", "copy", "origin/topic~1"]);
    assert_eq!(read(&team).await["onlyThere"]["total"], 1);
    assert_eq!(delete(&team, &seen).await, json!({ "kind": "done" }));
    assert_eq!(team.in_remote(TOPIC), "");
    assert!(!is_known(&team));
    assert_ne!(bench.test.git(&["for-each-ref", "refs/heads/copy"]), "");
}

#[tokio::test]
async fn a_branch_that_has_moved_stays() {
    let team = with_topic().await;
    let seen = read(&team).await;
    commit(&team.colleague, "three.txt");
    team.colleague.git(&["push", "--quiet", "origin", "topic"]);
    let theirs = team.in_remote(TOPIC);
    assert_eq!(delete(&team, &seen).await, json!({ "kind": "changed" }));
    assert_eq!(team.in_remote(TOPIC), theirs);
    // Ora si vede anche il commit nuovo.
    let seen = read(&team).await;
    assert_eq!(seen["commit"], theirs);
    assert_eq!(seen["onlyThere"]["total"], 3);
    assert_eq!(delete(&team, &seen).await["kind"], "done");
}

#[tokio::test]
async fn somebody_else_may_have_deleted_it_already() {
    let team = with_topic().await;
    let seen = read(&team).await;
    team.colleague
        .git(&["push", "--quiet", "origin", "--delete", "topic"]);
    assert_eq!(
        delete(&team, &seen).await,
        json!({ "kind": "already_gone" })
    );
    assert!(!is_known(&team));
    let input = json!({ "remote": "origin", "name": "topic" });
    let missing = team.bench.try_call("push.read_deleted", input).await;
    assert_eq!(missing, Err(ErrorCode::RemoteBranchMissing));
}

/// Il server di solito non lascia eliminare il branch principale.
#[tokio::test]
async fn the_main_branch_is_defended_by_the_server() {
    let team = team().await;
    let input = json!({ "remote": "origin", "name": "main" });
    let seen = team.bench.call("push.read_deleted", input).await;
    assert_eq!(seen["onlyThere"]["total"], 0);
    let input = json!({ "remote": "origin", "name": "main", "seen": seen["commit"] });
    let outcome = team.bench.call("push.delete_branch", input).await;
    assert_eq!(outcome["kind"], "rejected", "{outcome}");
    assert_ne!(team.in_remote("refs/heads/main"), "");
}

#[tokio::test]
async fn a_tag_goes_away_only_if_it_is_the_same() {
    let team = team().await;
    let bench = &team.bench;
    let tag = json!({ "remote": null, "name": "v1" });
    let delete = || bench.try_call("push.delete_tag", tag.clone());
    assert_eq!(delete().await, Err(ErrorCode::FilesChanged));
    bench
        .test
        .git(&["tag", "--annotate", "--message=Out", "v1"]);
    assert_eq!(delete().await, Ok(json!({ "kind": "already_gone" })));
    bench.call("push.tag", tag.clone()).await;
    bench.test.git(&["tag", "--force", "v1", "HEAD~1"]);
    assert_eq!(delete().await, Ok(json!({ "kind": "changed" })));
    assert_ne!(team.in_remote("refs/tags/v1"), "");
    let theirs = team.in_remote("refs/tags/v1");
    bench.test.git(&["update-ref", "refs/tags/v1", &theirs]);
    assert_eq!(delete().await, Ok(json!({ "kind": "done" })));
    assert_eq!(team.in_remote("refs/tags/v1"), "");
    assert_ne!(bench.test.git(&["tag", "--list", "v1"]), "");
}
