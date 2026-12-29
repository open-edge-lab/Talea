//! Quando un pull non può unire nulla: lo dice, e non cambia né branch né file.

use std::process::Command;

use serde_json::json;
use talea_core::ErrorCode;

use super::{lines, team};

/// Dal terminale `git pull` lo sovrascriverebbe in silenzio.
#[tokio::test]
async fn an_ignored_file_stops_the_pull() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague
        .git(&["config", "advice.addIgnoredFile", "false"]);
    team.colleague.write("local.env", "THEIRS\n");
    team.colleague.git(&["add", "--force", "local.env"]);
    team.colleague_sends("theirs.txt", "theirs\n");
    team.fetch().await;
    bench.test.write("local.env", "SECRET\n");
    let before = bench.picture();
    for way in ["merge", "rebase"] {
        assert_eq!(team.pull_refused(way).await, ErrorCode::FilesInTheWay);
        assert_eq!(bench.picture(), before, "{way}");
    }
}

#[tokio::test]
async fn a_pull_says_why_it_cannot_start() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
    let requests = team.server.requests().len();
    let run = |arguments: &[&str]| bench.test.git(arguments);
    run(&["switch", "--quiet", "--create", "alone"]);
    assert_eq!(team.pull_refused("merge").await, ErrorCode::NoUpstream);
    run(&["switch", "--quiet", "--detach"]);
    assert_eq!(team.pull_refused("merge").await, ErrorCode::NotOnBranch);
    run(&["switch", "--quiet", "main"]);
    bench.test.write("shared.txt", &lines(&[(2, "MINE")]));
    bench.test.commit("Mine");
    assert_eq!(team.server.requests().len(), requests);

    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    let requests = team.server.requests().len();
    assert_eq!(team.pull_refused("merge").await, ErrorCode::OperationPaused);
    assert_eq!(team.server.requests().len(), requests);
    bench.call("paused.abort", json!({})).await;

    // Un collega ha eliminato il branch.
    run(&["config", "branch.main.merge", "refs/heads/gone"]);
    let refused = team.pull_refused("merge").await;
    assert_eq!(refused, ErrorCode::RemoteBranchMissing);
}

/// Mentre si scarica l'utente può continuare a lavorare, anche altrove.
#[tokio::test]
async fn a_branch_chosen_in_the_meantime_is_not_changed() {
    let team = team().await;
    let bench = &team.bench;
    team.colleague_sends("theirs.txt", "theirs\n");
    bench.test.git(&["branch", "elsewhere"]);
    let before = bench.test.git(&["rev-parse", "main"]);
    let mut leaving = Command::new("git");
    leaving.args(["switch", "--quiet", "elsewhere"]);
    leaving.current_dir(bench.test.work_tree());
    leaving.envs(bench.test.variables());
    team.server
        .meanwhile(move || assert!(leaving.status().unwrap().success()));
    let outcome = team.pull("merge").await;
    assert_eq!(outcome, json!({ "kind": "branch_changed" }));
    assert_eq!(
        bench.test.git(&["rev-parse", "main", "elsewhere"]),
        format!("{before}\n{before}")
    );
}
