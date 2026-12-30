//! Per Windows e macOS `origin/Main` e `origin/main` sono lo stesso file. Chi può creare un branch nel remoto non deve
//! poter far passare i suoi commit per quelli di un altro.

use std::time::Duration;

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::{GitServer, TestRepository};

use super::bench::Bench;
use super::team::Team;

/// Un collega ha inviato un commit in `main`, e uno sconosciuto un altro in `Main`.
struct Stranger {
    team: Team,
    reviewed: String,
    strange: String,
}

impl Stranger {
    async fn new() -> Self {
        let this = Self::before().await;
        this.arrives("Main");
        this
    }

    /// `Main` non c'è ancora.
    async fn before() -> Self {
        let team = Team::sharing(TestRepository::with_commit()).await;
        team.colleague_sends("theirs.txt", "theirs\n");
        let colleague = &team.colleague;
        let reviewed = colleague.git(&["rev-parse", "HEAD"]);
        colleague.git(&["switch", "--quiet", "--create", "strange"]);
        colleague.write("strange.txt", "strange\n");
        colleague.commit("Strange");
        colleague.git(&["push", "--quiet", "origin", "strange"]);
        let strange = colleague.git(&["rev-parse", "HEAD"]);
        colleague.git(&["switch", "--quiet", "main"]);
        Self {
            team,
            reviewed,
            strange,
        }
    }

    fn arrives(&self, name: &str) {
        self.team.server.add_packed("team.git", name, &self.strange);
    }

    /// `origin/main` porta al commit del collega, sia per nome sia nell'elenco che mostra il grafo.
    fn main_is_right(&self, when: &str) {
        let git = |arguments: &[&str]| self.team.bench.test.git(arguments);
        assert_eq!(self.team.known(), self.reviewed, "{when}");
        let listed = git(&[
            "for-each-ref",
            "--format=%(objectname) %(refname)",
            "refs/remotes/origin/main",
        ]);
        let expected = format!("{} refs/remotes/origin/main", self.reviewed);
        assert_eq!(listed, expected, "{when}");
    }

    async fn pull(&self) -> String {
        let outcome = self.team.pull("merge").await;
        outcome["kind"].as_str().unwrap().to_owned()
    }

    fn tip(&self) -> String {
        self.team.bench.test.git(&["rev-parse", "main"])
    }
}

#[tokio::test]
async fn a_pull_does_not_receive_them() {
    let stranger = Stranger::new().await;
    let bench = &stranger.team.bench;
    // Talea si era chiusa prima di toglierlo.
    let old = "refs/talea/arrived-1-0123";
    bench.test.git(&["update-ref", old, "HEAD"]);
    for expected in ["done", "up_to_date"] {
        assert_eq!(stranger.pull().await, expected);
        assert_eq!(stranger.tip(), stranger.reviewed);
        stranger.main_is_right(expected);
    }
    assert_eq!(bench.text("strange.txt"), None);
    // Il posto in cui si è letto non resta.
    let left = async {
        while !bench.test.git(&["for-each-ref", "refs/talea"]).is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), left)
        .await
        .unwrap();
}

/// Talea scarica da sé ogni pochi minuti.
#[tokio::test]
async fn fetches_keep_them_apart() {
    let mut stranger = Stranger::new().await;
    for when in ["first", "second", "third"] {
        stranger.team.fetch().await;
        stranger.main_is_right(when);
    }
    let main = json!({ "kind": "remote", "remote": "origin", "name": "main" });
    let input = json!({ "branch": main, "localChanges": "put_aside" });
    let bench = &stranger.team.bench;
    bench.call("merge.fast_forward", input).await;
    assert_eq!(stranger.tip(), stranger.reviewed);

    stranger.team.colleague_sends("more.txt", "more\n");
    stranger.reviewed = stranger.team.colleague.git(&["rev-parse", "HEAD"]);
    assert_eq!(stranger.pull().await, "done");
    assert_eq!(stranger.tip(), stranger.reviewed);
    stranger.main_is_right("after a pull");
    stranger.team.fetch().await;
    stranger.main_is_right("after everything");
    assert_eq!(stranger.team.bench.text("strange.txt"), None);
}

/// Lo sconosciuto arriva mentre Talea è aperta, e sa già quali branch ci sono.
#[tokio::test]
async fn someone_who_arrives_later_is_kept_apart_too() {
    let stranger = Stranger::before().await;
    stranger.team.fetch().await;
    stranger.arrives("Main");
    for when in ["first", "second"] {
        stranger.team.fetch().await;
        stranger.main_is_right(when);
    }
    assert_eq!(stranger.pull().await, "done");
    assert_eq!(stranger.tip(), stranger.reviewed);
}

/// Dal terminale git li confonde, e poi si rifiuta di scaricare: Talea rimette a posto.
#[tokio::test]
async fn what_the_terminal_confused_is_put_right() {
    for is_pull_first in [true, false] {
        let stranger = Stranger::new().await;
        let bench = &stranger.team.bench;
        for _ in 0..2 {
            bench.terminal(&["fetch", "--quiet", "origin"]);
        }
        if is_pull_first {
            assert_eq!(stranger.pull().await, "done");
            assert_eq!(stranger.tip(), stranger.reviewed);
        }
        stranger.team.fetch().await;
        stranger.main_is_right(if is_pull_first { "pull" } else { "fetch" });
        let expected = if is_pull_first { "up_to_date" } else { "done" };
        assert_eq!(stranger.pull().await, expected);
        assert_eq!(stranger.tip(), stranger.reviewed);
    }
}

/// A essere scritta in un altro modo può essere solo la cartella.
#[tokio::test]
async fn a_folder_in_other_letters_does_not_help_them() {
    let stranger = Stranger::before().await;
    let (team, reviewed) = (&stranger.team, &stranger.reviewed);
    let run = |arguments: &[&str]| team.bench.test.git(arguments);
    let own = format!("{reviewed}:refs/heads/release/1.0");
    team.colleague.git(&["push", "--quiet", "origin", &own]);
    run(&["branch", "release/1.0"]);
    run(&["config", "branch.release/1.0.remote", "origin"]);
    let merge = "refs/heads/release/1.0";
    run(&["config", "branch.release/1.0.merge", merge]);
    team.fetch().await;
    stranger.arrives("Release/1.0");
    stranger.arrives("Release/other");
    for when in ["first", "second"] {
        team.fetch().await;
        let known = run(&["rev-parse", "refs/remotes/origin/release/1.0"]);
        assert_eq!(&known, reviewed, "{when}");
    }
    run(&["switch", "--quiet", "release/1.0"]);
    assert_eq!(stranger.pull().await, "done");
    assert_eq!(&run(&["rev-parse", "HEAD"]), reviewed);
}

/// `main` non c'è più, e al suo posto resta solo il branch dello sconosciuto.
#[tokio::test]
async fn a_branch_that_is_gone_is_not_replaced_by_theirs() {
    let stranger = Stranger::before().await;
    stranger.team.fetch().await;
    stranger.arrives("Main");
    let server = &stranger.team.server;
    server.git("team.git", &["update-ref", "-d", "refs/heads/main"]);
    let before = stranger.tip();
    let bench = &stranger.team.bench;
    for _ in 0..2 {
        let refused = bench.try_call("pull.merge", json!({})).await;
        assert_eq!(refused, Err(ErrorCode::RemoteBranchMissing));
        assert_eq!(stranger.tip(), before);
        stranger.team.fetch().await;
    }
    assert_eq!(bench.text("strange.txt"), None);
}

/// Chi prova una pull request con il programma di GitHub ne segue il numero, che non è un branch. Un branch con quello
/// stesso nome può averlo creato chiunque.
#[tokio::test]
async fn a_request_is_not_replaced_by_a_branch_named_like_it() {
    let stranger = Stranger::before().await;
    let Stranger {
        team,
        reviewed,
        strange,
    } = &stranger;
    let request = "refs/pull/12/head";
    let server = |name: &str, commit: &str| {
        team.server.git("team.git", &["update-ref", name, commit]);
    };
    server(request, reviewed);
    server(&format!("refs/heads/{request}"), strange);
    let run = |arguments: &[&str]| team.bench.test.git(arguments);
    let rule = "+refs/pull/*/head:refs/remotes/origin/pr/*";
    run(&["config", "--add", "remote.origin.fetch", rule]);
    team.bench.trust().await;
    run(&["switch", "--quiet", "--create", "trial"]);
    run(&["config", "branch.trial.remote", "origin"]);
    run(&["config", "branch.trial.merge", request]);
    assert_eq!(stranger.pull().await, "done");
    let known = run(&["rev-parse", "HEAD", "refs/remotes/origin/pr/12"]);
    assert_eq!(known, format!("{reviewed}\n{reviewed}"));
}

/// Un clone comincia dal branch principale, anche quando un altro ha un nome che sembra più normale.
#[tokio::test]
async fn a_clone_starts_from_the_right_branch() {
    for (main, other) in [("main", "Main"), ("Develop", "develop")] {
        let source = TestRepository::with_commit();
        source.write("reviewed.txt", "reviewed\n");
        source.commit("Reviewed");
        let reviewed = source.git(&["rev-parse", "HEAD"]);
        source.write("strange.txt", "strange\n");
        source.commit("Strange");
        let strange = source.git(&["rev-parse", "HEAD"]);
        let server = GitServer::start();
        let url = server.create("team.git");
        let sent = format!("{reviewed}:refs/heads/{main}");
        source.git(&["push", "--quiet", &url, &sent, "HEAD:refs/heads/strange"]);
        let head = format!("refs/heads/{main}");
        server.git("team.git", &["symbolic-ref", "HEAD", &head]);
        server.add_packed("team.git", other, &strange);

        let bench = Bench::new(TestRepository::with_commit()).await;
        let folder = bench.test.parent().join("cloned");
        let input = json!({ "address": url, "folder": folder });
        bench.call_general("repo.clone", input).await.unwrap();
        let inside = |arguments: &[&str]| {
            let folder = ["-C", folder.to_str().unwrap()];
            bench.test.git(&[&folder, arguments].concat())
        };
        assert_eq!(inside(&["rev-parse", "HEAD"]), reviewed, "{main}");
        assert_eq!(inside(&["symbolic-ref", "--short", "HEAD"]), main);
        assert!(!folder.join("strange.txt").exists());
        assert_eq!(inside(&["status", "--porcelain"]), "");
    }
}
