//! Mettere il proprio branch al posto di quello del remoto.

use serde_json::{Value, json};

use super::{Team, commit, head, origin, sent, team};

async fn forecast(team: &Team) -> Value {
    let found = team.bench.call("push.read_overwritten", json!({})).await;
    assert_eq!(found["kind"], "ready", "{found}");
    found["difference"].clone()
}

async fn overwrite(team: &Team, difference: &Value) -> Value {
    let input = json!({
        "branch": difference["branch"],
        "remote": difference["to"]["remote"],
        "name": difference["to"]["name"],
        "seen": difference["commit"],
    });
    team.bench.call("push.overwrite", input).await
}

/// Chi ha corretto un commit già inviato non deve unirlo a quello di prima: tornerebbe doppio.
#[tokio::test]
async fn a_corrected_commit_takes_the_place_of_the_old_one() {
    let team = team().await;
    let bench = &team.bench;
    commit(&bench.test, "one.txt");
    team.push().await;
    bench.test.write("one.txt", "corrected\n");
    bench
        .test
        .git(&["commit", "--quiet", "--amend", "--all", "--no-edit"]);
    let outcome = team.push().await;
    assert_eq!(outcome["kind"], "behind");
    let difference = &outcome["difference"];
    assert_eq!(difference["isOwnRewrite"], true);
    assert_eq!(difference["missing"]["total"], 1);
    assert_eq!(forecast(&team).await, *difference);
    assert_eq!(overwrite(&team, difference).await, sent("main", None, 0));
    assert_eq!(team.in_remote("refs/heads/main"), head(bench));
}

/// Dopo un rebase i commit sono altri, ma dentro c'è lo stesso: non si perde nulla, e non serve spaventare.
#[tokio::test]
async fn replayed_commits_are_not_lost() {
    let team = team().await;
    let bench = &team.bench;
    commit(&bench.test, "one.txt");
    commit(&bench.test, "two.txt");
    team.push().await;
    bench.test.git(&["reset", "--quiet", "--hard", "HEAD~2"]);
    commit(&bench.test, "zero.txt");
    bench
        .test
        .git(&["cherry-pick", "origin/main~1", "origin/main"]);
    let difference = team.push().await["difference"].clone();
    assert_eq!(difference["missing"], json!({ "commits": [], "total": 0 }));
    assert_eq!(difference["isOwnRewrite"], true);
    assert_eq!(overwrite(&team, &difference).await["kind"], "done");
}

/// L'utente ha ricevuto il lavoro di un collega e poi è tornato indietro: non per questo è superato.
#[tokio::test]
async fn work_of_a_colleague_is_never_taken_for_an_old_version() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends("theirs.txt", "theirs\n");
    team.colleague
        .git(&["config", "user.email", "bruno@example.com"]);
    team.colleague_sends("again.txt", "theirs\n");
    bench.call("pull.merge", json!({})).await;
    bench.test.git(&["reset", "--quiet", "--hard", "HEAD~2"]);
    commit(&bench.test, "mine.txt");
    let difference = team.push().await["difference"].clone();
    assert_eq!(difference["isOwnRewrite"], false);
    assert_eq!(difference["missing"]["total"], 2);
}

/// Mentre l'utente legge che cosa si perde, arriva dell'altro: quello non l'ha visto.
#[tokio::test]
async fn what_the_user_has_not_seen_is_not_overwritten() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends("theirs.txt", "theirs\n");
    team.fetch().await;
    commit(&bench.test, "mine.txt");
    let seen = forecast(&team).await;
    assert_eq!(seen["missing"]["total"], 1);
    team.colleague_sends("later.txt", "theirs\n");
    let theirs = team.in_remote("refs/heads/main");
    let outcome = overwrite(&team, &seen).await;
    assert_eq!(outcome["kind"], "behind");
    assert_eq!(outcome["difference"]["commit"], theirs);
    assert_eq!(outcome["difference"]["missing"]["total"], 2);
    assert_eq!(team.in_remote("refs/heads/main"), theirs);
    // Ora che l'ha visto può decidere.
    let outcome = overwrite(&team, &outcome["difference"]).await;
    assert_eq!(outcome, sent("main", None, 0));
    assert_eq!(team.in_remote("refs/heads/main"), head(bench));
}

#[tokio::test]
async fn a_branch_that_is_gone_is_simply_sent_again() {
    let team = team().await;
    let bench = &team.bench;
    bench.test.git(&["switch", "--quiet", "--create", "topic"]);
    commit(&bench.test, "one.txt");
    let input = json!({ "remote": "origin", "name": "topic" });
    bench.call("push.publish", input).await;
    bench
        .test
        .git(&["commit", "--quiet", "--amend", "--message=Other"]);
    let seen = forecast(&team).await;
    team.server
        .git("team.git", &["update-ref", "-d", "refs/heads/topic"]);
    assert_eq!(overwrite(&team, &seen).await, sent("topic", None, 0));
    assert_eq!(team.in_remote("refs/heads/topic"), head(bench));
}

#[tokio::test]
async fn there_may_be_nothing_to_overwrite() {
    let team = team().await;
    let bench = &team.bench;
    let same = forecast(&team).await;
    assert_eq!(same["missing"]["total"], 0);
    assert_eq!(same["to"], origin("main"));
    bench.test.git(&["switch", "--quiet", "--create", "topic"]);
    let found = bench.call("push.read_overwritten", json!({})).await;
    assert_eq!(found["kind"], "undecided");
    bench.test.git(&["config", "branch.topic.remote", "origin"]);
    bench
        .test
        .git(&["config", "branch.topic.merge", "refs/heads/topic"]);
    let found = bench.call("push.read_overwritten", json!({})).await;
    assert_eq!(found, json!({ "kind": "nothing_there" }));
}
