//! Inviare ai colleghi: dove si dice, tutto o niente, e senza mai coprire il loro lavoro di nascosto.

mod deleting;
mod destinations;
mod overwriting;
mod refusals;
mod unexpected;

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::Bench;
use super::team::Team;

async fn team() -> Team {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\n");
    test.commit("Second");
    Team::sharing(test).await
}

fn origin(name: &str) -> Value {
    json!({ "remote": "origin", "name": name })
}

fn sent(name: &str, commits: Option<u64>, tags: usize) -> Value {
    json!({ "kind": "done", "to": origin(name), "commits": commits, "tags": tags })
}

impl Team {
    async fn push(&self) -> Value {
        self.bench
            .call("push.branch", json!({ "withTags": false }))
            .await
    }

    /// Commit a cui si trova un branch, o un tag, nel remoto.
    fn in_remote(&self, name: &str) -> String {
        let arguments = ["for-each-ref", "--format=%(objectname)", name];
        self.server.git("team.git", &arguments).trim().to_owned()
    }
}

fn head(bench: &Bench) -> String {
    bench.test.git(&["rev-parse", "HEAD"])
}

fn commit(test: &TestRepository, name: &str) {
    test.write(name, "text\n");
    test.commit(&format!("Add {name}"));
}

#[tokio::test]
async fn new_commits_reach_the_remote() {
    let team = team().await;
    let bench = &team.bench;
    let nothing = json!({ "kind": "up_to_date", "to": origin("main") });
    assert_eq!(team.push().await, nothing);

    commit(&bench.test, "one.txt");
    commit(&bench.test, "two.txt");
    // Il lavoro in corso resta dov'è.
    bench.test.write("shared.txt", "a\nb\nMINE\n");
    bench.test.git(&["add", "shared.txt"]);
    bench.test.write("new.txt", "mine\n");
    let before = bench.picture().split_off(1);
    assert_eq!(team.push().await, sent("main", Some(2), 0));
    assert_eq!(team.in_remote("refs/heads/main"), head(bench));
    assert_eq!(team.known(), head(bench));
    assert_eq!(bench.picture().split_off(1), before);
    assert_eq!(team.push().await, nothing);
}

/// I tag con un messaggio vanno insieme ai commit solo se lo si chiede. Gli altri restano appunti di chi li ha messi.
#[tokio::test]
async fn tags_go_when_asked() {
    let team = team().await;
    let bench = &team.bench;
    commit(&bench.test, "one.txt");
    bench
        .test
        .git(&["tag", "--annotate", "--message=Out", "v1"]);
    bench.test.git(&["tag", "note"]);
    assert_eq!(team.push().await, sent("main", Some(1), 0));
    assert_eq!(team.in_remote("refs/tags"), "");
    let with_tags = json!({ "withTags": true });
    let outcome = bench.call("push.branch", with_tags.clone()).await;
    assert_eq!(outcome, sent("main", Some(0), 1));
    assert_eq!(team.in_remote("refs/tags"), team.in_remote("refs/tags/v1"));
    let outcome = bench.call("push.branch", with_tags).await;
    assert_eq!(outcome["kind"], "up_to_date");

    let tag = |name: &str| json!({ "remote": null, "name": name });
    let outcome = bench.call("push.tag", tag("note")).await;
    assert_eq!(outcome, json!({ "kind": "done", "remote": "origin" }));
    assert_ne!(team.in_remote("refs/tags/note"), "");
    let outcome = bench.call("push.tag", tag("note")).await;
    assert_eq!(outcome["kind"], "up_to_date");
    // Un collega può averlo già scaricato: nel remoto resta quello.
    let first = team.in_remote("refs/tags/note");
    bench.test.git(&["tag", "--force", "note", "HEAD~1"]);
    assert_eq!(bench.call("push.tag", tag("note")).await["kind"], "taken");
    assert_eq!(team.in_remote("refs/tags/note"), first);
}

/// Il caso di ogni giorno: un collega ha inviato prima.
#[tokio::test]
async fn work_of_a_colleague_comes_before() {
    let team = team().await;
    let bench = &team.bench;
    commit(&bench.test, "mine.txt");
    team.colleague_sends("theirs.txt", "theirs\n");
    let theirs = team.in_remote("refs/heads/main");
    // La prima volta Talea non lo sa, la seconda sì.
    for _ in 0..2 {
        let outcome = team.push().await;
        assert_eq!(outcome["kind"], "behind");
        let difference = &outcome["difference"];
        assert_eq!(difference["branch"], "main");
        assert_eq!(difference["to"], origin("main"));
        assert_eq!(difference["commit"], theirs);
        assert_eq!(difference["isOwnRewrite"], false);
        assert_eq!(difference["missing"]["total"], 1);
        let missing = &difference["missing"]["commits"][0];
        assert_eq!(missing["subject"], "Change theirs.txt");
        assert_eq!(team.in_remote("refs/heads/main"), theirs);
        assert_eq!(team.known(), theirs);
    }
    assert_eq!(bench.call("pull.merge", json!({})).await["kind"], "done");
    // Il mio commit, e quello di unione.
    assert_eq!(team.push().await, sent("main", Some(2), 0));
    assert_eq!(team.in_remote("refs/heads/main"), head(bench));
}

/// Fra la domanda "che cosa c'è?" e la risposta "ecco i miei commit" passa un istante, e un collega ci si infila.
#[tokio::test]
async fn a_colleague_who_is_faster_is_noticed() {
    let team = team().await;
    let bench = &team.bench;
    commit(&bench.test, "mine.txt");
    commit(&team.colleague, "theirs.txt");
    let theirs = team.colleague.git(&["rev-parse", "HEAD"]);
    team.colleague
        .git(&["push", "--quiet", "origin", "HEAD:refs/heads/aside"]);
    let server = team.server.repository("team.git");
    let moved = theirs.clone();
    team.server.meanwhile(move || {
        let mut git = std::process::Command::new("git");
        let place = format!("--git-dir={}", server.display());
        let arguments = [&place, "update-ref", "refs/heads/main", &moved];
        assert!(git.args(arguments).status().unwrap().success());
    });
    let outcome = team.push().await;
    assert_eq!(outcome["kind"], "behind", "{outcome}");
    let missing = &outcome["difference"]["missing"];
    assert_eq!(missing["commits"][0]["subject"], "Add theirs.txt");
    assert_eq!(team.in_remote("refs/heads/main"), theirs);
}
