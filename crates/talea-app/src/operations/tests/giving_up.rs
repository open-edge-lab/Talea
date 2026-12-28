//! Abbandonare un'operazione quando qualcosa si mette in mezzo: un altro programma usa lo stage, un file è nascosto a
//! git, dal rebase si è già usciti.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::faults::{Fault, Faults, Step};
use talea_testkit::TestRepository;

use super::abandoning::every_operation;
use super::bench::{
    Bench, abandoned, blocked, conflicts, done, merge_topic as merge, rebase_topic as rebase, side,
    with_conflict,
};

const MINE: &str = "password=mine\n";

/// Oltre al conflitto, `topic` porta una correzione e un file nuovo.
pub fn with_more_arrivals() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.write("library.txt", "1\n2\n3\n4\n5\n6\n7\n8\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.write("library.txt", "1\n2\n3\n4\n5\n6\n7\nCORRECTED\n");
    test.write("feature.txt", "feature\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.write("library.txt", "MAIN\n2\n3\n4\n5\n6\n7\n8\n");
    test.commit("Main");
    test
}

/// Un altro programma tiene occupato lo stage, come `git commit -a` con l'editor aperto. Se ci si ferma, non deve
/// essere cambiato nulla: né prima di cominciare, né a metà.
#[tokio::test]
async fn nothing_changes_while_the_stage_is_in_use() {
    for index in 0..3 {
        for is_half_way in [false, true] {
            let test = with_more_arrivals();
            let (operation, input) = every_operation(&test)[index].clone();
            let bench = Bench::new(test).await;
            let start = bench.picture();
            assert_eq!(bench.call(operation, input).await, conflicts());
            let before = bench.picture();
            let lock = bench.test.work_tree().join(".git/index.lock");
            let take = {
                let lock = lock.clone();
                move || std::fs::write(lock, "DIRC").unwrap()
            };
            let faults = if is_half_way {
                // La prima scrittura è l'appunto che si sta abbandonando.
                Faults::at(Step::Writing, 1, Fault::Meanwhile(Box::new(take)))
            } else {
                take();
                Faults::default()
            };
            let abandoning = faults.during(bench.try_call("paused.abort", json!({})));
            let case = format!("{operation}, half way: {is_half_way}");
            assert_eq!(
                abandoning.await,
                Some(Err(ErrorCode::RepositoryBusy)),
                "{case}"
            );
            assert_eq!(bench.picture(), before, "{case}");
            std::fs::remove_file(lock).unwrap();
            let outcome = bench.call("paused.abort", json!({})).await;
            assert_eq!(outcome, abandoned(false), "{case}");
            assert_eq!(bench.picture(), start, "{case}");
        }
    }
}

/// Talea si chiude un attimo prima di dimenticare l'unione: i conflitti sembrano risolti, ma dell'altro branch non c'è
/// nulla. Concludendola risulterebbe già dentro.
#[tokio::test]
async fn a_merge_that_was_half_given_up_cannot_be_concluded() {
    let bench = Bench::new(with_more_arrivals()).await;
    let start = bench.picture();
    bench.call("merge.start", merge("keep")).await;
    let count = Faults::default();
    count
        .during(bench.try_call("paused.abort", json!({})))
        .await;
    let forgetting = count.reached(Step::Changing);
    let forgetting = forgetting
        .iter()
        .rposition(|name| *name == "merge")
        .unwrap();

    let bench = Bench::new(with_more_arrivals()).await;
    bench.call("merge.start", merge("keep")).await;
    let closing = Faults::at(Step::Changing, forgetting, Fault::Close);
    let closed = closing.during(bench.try_call("paused.abort", json!({})));
    assert_eq!(closed.await, None);
    let bench = bench.restarted().await;
    let refused = bench.try_call("paused.continue", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::OperationHalfAbandoned));
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    assert_eq!(bench.picture().len(), start.len());
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
}

/// L'operazione ha portato un file, e durante la pausa l'utente ci ha scritto la sua password e ne ha nascosto le
/// modifiche a git: nello stato non compare.
#[tokio::test]
async fn hidden_changes_stay() {
    for flag in ["--assume-unchanged", "--skip-worktree"] {
        for index in [0, 2] {
            let test = with_more_arrivals();
            let (operation, input) = every_operation(&test)[index].clone();
            let bench = Bench::new(test).await;
            bench.call(operation, input).await;
            bench.test.write("library.txt", MINE);
            bench.test.git(&["update-index", flag, "library.txt"]);
            let case = format!("{operation}, {flag}");
            if operation == "commit.cherry_pick" {
                let outcome = bench.call("paused.skip", json!({})).await;
                assert_eq!(outcome, blocked(&["library.txt"]), "{case}");
            }
            let outcome = bench.call("paused.abort", json!({})).await;
            assert_eq!(outcome, abandoned(false), "{case}");
            assert_eq!(bench.text("library.txt").as_deref(), Some(MINE), "{case}");
        }
    }
}

/// Un file nascosto e mai toccato torna com'era: non deve sparire, né restare com'era a metà.
#[tokio::test]
async fn a_hidden_file_goes_back_with_the_others() {
    for flag in ["--assume-unchanged", "--skip-worktree"] {
        for index in 0..3 {
            let test = with_more_arrivals();
            let (operation, input) = every_operation(&test)[index].clone();
            let bench = Bench::new(test).await;
            let before = bench.text("library.txt");
            bench.call(operation, input).await;
            bench.test.git(&["update-index", flag, "library.txt"]);
            let outcome = bench.call("paused.abort", json!({})).await;
            let case = format!("{operation}, {flag}");
            assert_eq!(outcome, abandoned(false), "{case}");
            assert_eq!(bench.text("library.txt"), before, "{case}");
        }
    }
}

/// Dal terminale si torna al branch e si crea un commit: il rebase è solo da dimenticare, e il commit resta.
#[tokio::test]
async fn a_rebase_that_was_left_takes_nothing_away() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.terminal(&["checkout", "--quiet", "--force", "main"]);
    bench.test.write("later.txt", "an hour of work\n");
    bench.test.commit("Later");
    bench.test.write("README.md", MINE);
    let head = bench.test.git(&["rev-parse", "main"]);
    let mut expected = abandoned(false);
    expected["isBranchBack"] = json!(false);
    assert_eq!(bench.call("paused.abort", json!({})).await, expected);
    assert_eq!(bench.status().await["paused"], Value::Null);
    assert_eq!(bench.test.git(&["rev-parse", "main"]), head);
    assert_eq!(bench.text("later.txt").unwrap(), "an hour of work\n");
    assert_eq!(bench.text("README.md").as_deref(), Some(MINE));
}

/// Un altro programma sposta il branch mentre il rebase è in pausa: abbandonando ci si torna, senza riportarlo
/// indietro.
#[tokio::test]
async fn a_branch_that_moved_meanwhile_stays_there() {
    let test = with_conflict();
    test.git(&["branch", "newer"]);
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("keep")).await;
    let tree = bench.test.git(&["rev-parse", "newer^{tree}"]);
    let newer = ["commit-tree", &tree, "-p", "newer", "-m", "Newer"];
    let newer = bench.test.git(&newer);
    bench.test.git(&["update-ref", "refs/heads/main", &newer]);
    let mut expected = abandoned(false);
    expected["isBranchBack"] = json!(false);
    assert_eq!(bench.call("paused.abort", json!({})).await, expected);
    assert_eq!(bench.test.git(&["rev-parse", "HEAD"]), newer);
    assert_eq!(bench.test.git(&["symbolic-ref", "--short", "HEAD"]), "main");
}

/// Talea si chiude mentre abbandona, un attimo prima di dimenticare l'operazione. In stage c'è anche qualcosa di mio, che
/// abbandonando ci resta: non deve far sembrare intera l'unione.
#[tokio::test]
async fn my_staged_files_do_not_hide_a_half_given_up_merge() {
    for name in ["notes.txt", "library.txt"] {
        let paused = async || {
            let bench = Bench::new(with_more_arrivals()).await;
            bench.call("merge.start", merge("keep")).await;
            let known = bench.text(name).unwrap_or_default();
            bench.test.write(name, &format!("{known}mine\n"));
            bench.terminal(&["add", name]);
            bench
        };
        let count = Faults::default();
        let bench = paused().await;
        let whole = count.during(bench.try_call("paused.abort", json!({})));
        assert_eq!(whole.await, Some(Ok(abandoned(false))), "{name}");
        let steps = count.reached(Step::Changing);
        let forgetting = steps.iter().rposition(|step| *step == "merge").unwrap();

        let bench = paused().await;
        let closing = Faults::at(Step::Changing, forgetting, Fault::Close);
        let closed = closing.during(bench.try_call("paused.abort", json!({})));
        assert_eq!(closed.await, None);
        let bench = bench.restarted().await;
        let refused = bench.try_call("paused.continue", json!({})).await;
        assert_eq!(refused, Err(ErrorCode::OperationHalfAbandoned), "{name}");
        bench.call("paused.abort", json!({})).await;
        assert!(bench.text(name).unwrap().contains("mine"), "{name}");

        // Ricominciandola è un'altra, e si può concludere.
        bench.terminal(&["stash", "push", "--quiet", "--include-untracked"]);
        bench.call("merge.start", merge("keep")).await;
        bench.call("conflict.choose", side("ours")).await;
        let concluded = bench.call("paused.continue", json!({})).await;
        assert_eq!(concluded, done(false), "{name}");
    }
}
