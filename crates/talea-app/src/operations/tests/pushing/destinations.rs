//! Dove finisce un branch.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::{Team, commit, head, origin, sent, team};
use crate::operations::tests::bench::Bench;

fn undecided(branch: &str, followed: &Value, remote: Option<&str>, remotes: &[&str]) -> Value {
    let choice = json!({
        "branch": branch,
        "followed": followed,
        "remote": remote,
        "remotes": remotes,
    });
    json!({ "kind": "undecided", "choice": choice })
}

async fn publish(team: &Team, remote: &str, name: &str) -> Value {
    let input = json!({ "remote": remote, "name": name });
    team.bench.call("push.publish", input).await
}

fn followed(bench: &Bench, branch: &str) -> String {
    let place = format!("refs/heads/{branch}");
    bench
        .test
        .git(&["for-each-ref", "--format=%(upstream:short)", &place])
}

/// La prima volta decide l'utente. Poi basta un clic.
#[tokio::test]
async fn a_new_branch_is_published_once() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.git(&["switch", "--quiet", "--create", "topic"]);
    commit(&bench.test, "one.txt");
    let requests = team.server.requests().len();
    let ask = undecided("topic", &Value::Null, Some("origin"), &["origin"]);
    assert_eq!(team.push().await, ask);
    assert_eq!(team.server.requests().len(), requests);

    assert_eq!(
        publish(&team, "origin", "topic").await,
        sent("topic", None, 0)
    );
    assert_eq!(team.in_remote("refs/heads/topic"), head(bench));
    assert_eq!(followed(bench, "topic"), "origin/topic");
    commit(&bench.test, "two.txt");
    assert_eq!(team.push().await, sent("topic", Some(1), 0));
}

/// `git switch --create topic origin/main` gli fa seguire `main`: inviando, i commit finirebbero lì.
#[tokio::test]
async fn commits_do_not_reach_main_by_surprise() {
    let team = team().await;
    let bench = &team.bench;
    let main = team.in_remote("refs/heads/main");
    let create = ["switch", "--quiet", "--create", "topic", "origin/main"];
    bench.test.git(&create);
    commit(&bench.test, "one.txt");
    let ask = undecided("topic", &origin("main"), Some("origin"), &["origin"]);
    assert_eq!(team.push().await, ask);
    assert_eq!(team.in_remote("refs/heads/main"), main);
    assert_eq!(publish(&team, "origin", "topic").await["kind"], "done");
    assert_eq!(followed(bench, "topic"), "origin/topic");
    assert_eq!(team.in_remote("refs/heads/main"), main);
}

/// Con un altro nome si può, se lo dice l'utente: e non deve ridirlo ogni volta.
#[tokio::test]
async fn a_chosen_name_is_remembered() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.git(&["switch", "--quiet", "--create", "topic"]);
    commit(&bench.test, "one.txt");
    assert_eq!(publish(&team, "origin", "mine/topic").await["kind"], "done");
    commit(&bench.test, "two.txt");
    assert_eq!(team.push().await, sent("mine/topic", Some(1), 0));
    assert_eq!(team.in_remote("refs/heads/topic"), "");
    // La scelta segue il branch anche se cambia nome, e non chiede di fidarsi di nulla.
    let rename = json!({ "name": "topic", "newName": "other" });
    bench.call("branch.rename", rename).await;
    commit(&bench.test, "three.txt");
    assert_eq!(team.push().await, sent("mine/topic", Some(1), 0));
}

/// Il branch c'è già, inviato dal terminale o da un altro computer.
#[tokio::test]
async fn publishing_never_covers_what_is_there() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague
        .git(&["switch", "--quiet", "--create", "topic"]);
    commit(&team.colleague, "theirs.txt");
    team.colleague.git(&["push", "--quiet", "origin", "topic"]);
    let theirs = team.in_remote("refs/heads/topic");
    bench.test.git(&["switch", "--quiet", "--create", "topic"]);
    commit(&bench.test, "mine.txt");
    let outcome = publish(&team, "origin", "topic").await;
    assert_eq!(outcome["kind"], "behind");
    assert_eq!(outcome["difference"]["commit"], theirs);
    assert_eq!(team.in_remote("refs/heads/topic"), theirs);
    bench.test.git(&["merge", "--quiet", "--no-edit", &theirs]);
    assert_eq!(
        publish(&team, "origin", "topic").await,
        sent("topic", Some(2), 0)
    );
}

/// Si riceve dal progetto e si invia alla propria copia.
#[tokio::test]
async fn a_fork_receives_and_the_project_is_still_followed() {
    let team = team().await;
    let bench = &team.bench;
    let fork = team.server.create("fork.git");
    bench.test.git(&["remote", "add", "fork", &fork]);
    bench.test.git(&["config", "remote.pushDefault", "fork"]);
    let create = ["switch", "--quiet", "--create", "topic", "origin/main"];
    bench.test.git(&create);
    commit(&bench.test, "one.txt");
    let ask = undecided("topic", &Value::Null, Some("fork"), &["fork", "origin"]);
    assert_eq!(team.push().await, ask);
    let to = json!({ "remote": "fork", "name": "topic" });
    let first = json!({ "kind": "done", "to": to, "commits": null, "tags": 0 });
    // Con più remoti la prima volta si guarda dove si invia.
    let asked = publish(&team, "fork", "topic").await;
    assert_eq!(asked["kind"], "unconfirmed", "{asked}");
    let seen = json!({ "name": "fork", "sendsTo": asked["remote"]["sendsTo"] });
    bench.call("remote.confirm", seen).await;
    assert_eq!(publish(&team, "fork", "topic").await, first);
    assert_eq!(followed(bench, "topic"), "origin/main");
    commit(&bench.test, "two.txt");
    let next = json!({ "kind": "done", "to": to, "commits": 1, "tags": 0 });
    assert_eq!(team.push().await, next);
    team.colleague_sends("theirs.txt", "theirs\n");
    assert_eq!(
        bench.call("pull.merge", json!({})).await["from"],
        "origin/main"
    );
}

/// Con `git clone --depth 1` git segue un branch solo, e degli altri non ricorda dove si trovano.
#[tokio::test]
async fn a_clone_of_one_branch_learns_the_others() {
    let team = team().await;
    let bench = &team.bench;
    let only = "+refs/heads/main:refs/remotes/origin/main";
    bench.test.git(&["config", "remote.origin.fetch", only]);
    bench.test.git(&["switch", "--quiet", "--create", "topic"]);
    commit(&bench.test, "one.txt");
    assert_eq!(publish(&team, "origin", "topic").await["kind"], "done");
    assert_eq!(followed(bench, "topic"), "origin/topic");
    commit(&bench.test, "two.txt");
    assert_eq!(team.push().await, sent("topic", Some(1), 0));
    assert_eq!(
        bench.call("pull.merge", json!({})).await["kind"],
        "up_to_date"
    );
}

#[tokio::test]
async fn there_must_be_something_to_send() {
    let bench = Bench::new(TestRepository::unborn()).await;
    let push = || bench.try_call("push.branch", json!({ "withTags": false }));
    assert_eq!(push().await, Err(ErrorCode::NoCommits));
    commit(&bench.test, "one.txt");
    let ask = undecided("main", &Value::Null, None, &[]);
    assert_eq!(push().await, Ok(ask));
    bench.test.git(&["switch", "--quiet", "--detach"]);
    assert_eq!(push().await, Err(ErrorCode::NotOnBranch));
}
