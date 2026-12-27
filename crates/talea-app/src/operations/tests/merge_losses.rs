//! Casi rari in cui un'unione non riuscita cancellava del lavoro, trovati da una revisione. In alcuni era git a farlo,
//! tornando indietro; in altri Talea, rimettendo delle copie più vecchie di ciò che l'utente aveva appena salvato.

use std::process::Command;

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, blocked, done, merge_topic as merge, rebase_topic, with_two_stories};
use super::trust::switch_to_topic;

const WORK: &str = "an hour of work\n";

/// Comando di git a un'ora precisa: fra due commit in comune, il primo per git è quello più recente.
fn at(test: &TestRepository, seconds: u32, arguments: &[&str]) {
    let date = format!("@{} +0000", 1_700_000_000 + seconds);
    let status = Command::new("git")
        .args(arguments)
        .current_dir(test.work_tree())
        .envs(test.variables())
        .envs(["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"].map(|name| (name, &date)))
        .status();
    assert!(status.unwrap().success(), "{arguments:?}");
}

/// Ognuno dei due branch ha già unito l'altro, senza vedere l'unione dell'altro: i commit in comune sono due. `first` è ciò
/// che `topic` ha fatto prima delle unioni.
fn with_crossed_merges(first: impl FnOnce(&TestRepository)) -> TestRepository {
    let test = TestRepository::with_commit();
    test.git(&["switch", "--quiet", "--create", "topic"]);
    first(&test);
    at(&test, 100, &["commit", "--quiet", "-m", "On topic"]);
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\n");
    test.git(&["add", "main.txt"]);
    at(&test, 200, &["commit", "--quiet", "-m", "On main"]);
    let [main, topic] = ["main", "topic"].map(|name| test.git(&["rev-parse", name]));
    at(&test, 300, &["merge", "--quiet", "--no-edit", &topic]);
    test.git(&["switch", "--quiet", "topic"]);
    at(&test, 400, &["merge", "--quiet", "--no-edit", &main]);
    test
}

#[tokio::test]
async fn a_repository_in_place_of_a_file_is_not_deleted() {
    let test = with_two_stories();
    std::fs::remove_file(test.work_tree().join("shared.txt")).unwrap();
    test.git(&["init", "--quiet", "shared.txt"]);
    let inside = ["-c", "user.name=Me", "-c", "user.email=me@example.com"];
    let commit = ["commit", "--quiet", "--allow-empty", "-m", "Inside"];
    test.git(&[&["-C", "shared.txt"][..], &inside, &commit].concat());
    test.write("shared.txt/work.txt", WORK);
    let bench = Bench::new(test).await;
    let head = || bench.test.git(&["-C", "shared.txt", "rev-parse", "HEAD"]);
    let before = head();
    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome, blocked(&["shared.txt"]));
    let refused = bench.try_call("merge.start", merge("put_aside")).await;
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(bench.text("shared.txt/work.txt").unwrap(), WORK);
    assert_eq!(head(), before);
    assert_eq!(bench.stashes(), 0);
}

/// `topic` ha portato il file, poi lo ha eliminato. Qui è cambiato in un commit, e ancora dopo.
#[tokio::test]
async fn every_common_commit_counts() {
    for option in [None, Some("--assume-unchanged"), Some("--skip-worktree")] {
        let test = with_crossed_merges(|test| {
            test.write("notes.txt", "a\nb\nc\nd\n");
            test.git(&["add", "notes.txt"]);
        });
        test.git(&["rm", "--quiet", "notes.txt"]);
        at(&test, 500, &["commit", "--quiet", "-m", "Deleted"]);
        test.git(&["switch", "--quiet", "main"]);
        test.write("notes.txt", "a\nb\nc\nOURS\n");
        at(&test, 600, &["commit", "--quiet", "--all", "-m", "Changed"]);
        test.write("notes.txt", "a\nb\nc\nOURS\nMINE\n");
        if let Some(option) = option {
            test.git(&["update-index", option, "notes.txt"]);
        }
        let bench = Bench::new(test).await;
        let before = bench.picture();
        let outcome = bench.try_call("merge.start", merge("keep")).await;
        let expected = match option {
            None => Ok(blocked(&["notes.txt"])),
            Some(_) => Err(ErrorCode::HiddenChangesInTheWay),
        };
        assert_eq!(outcome, expected, "{option:?}");
        assert_eq!(bench.picture(), before, "{option:?}");
    }
}

/// Lo stesso, per un file con una password: `topic` non lo registra più e lo ignora, poi lo riporta.
#[tokio::test]
async fn an_ignored_file_that_comes_back_is_not_overwritten() {
    let test = with_crossed_merges(|test| {
        test.write(".gitignore", "settings.ini\n");
        test.git(&["add", ".gitignore"]);
    });
    test.write("settings.ini", "default\n");
    test.git(&["add", "--force", "settings.ini"]);
    at(&test, 500, &["commit", "--quiet", "-m", "Brought back"]);
    test.git(&["switch", "--quiet", "main"]);
    test.write("settings.ini", "my password\n");
    let bench = Bench::new(test).await;
    let refused = bench.refused("merge.start", merge("keep")).await;
    assert_eq!(refused, ErrorCode::FilesInTheWay);
}

/// File nascosto a git, al cui posto l'utente ha messo altro: nello stato non compare. `topic` cambia tutti i file, tranne
/// `elsewhere.txt`.
fn with_hidden_file_replaced(name: &str, option: &str, by: &str) -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\n");
    test.write("conf/app.ini", "a\nb\nc\n");
    test.write("elsewhere.txt", "a\nb\nc\n");
    test.commit("Base");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\nc\n");
    test.write("conf/app.ini", "TOPIC\nb\nc\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\n");
    test.commit("Main");
    test.git(&["update-index", option, name]);
    let place = test.work_tree().join(name);
    std::fs::remove_file(&place).unwrap();
    if place.parent() != Some(test.work_tree()) {
        std::fs::remove_dir(place.parent().unwrap()).unwrap();
    }
    test.write(by, WORK);
    test
}

#[tokio::test]
async fn what_replaced_a_hidden_file_is_not_deleted() {
    for option in ["--assume-unchanged", "--skip-worktree"] {
        for (name, by) in [
            ("shared.txt", "shared.txt/inner.txt"),
            ("shared.txt", "shared.txt/secret.env"),
            ("conf/app.ini", "conf"),
            ("elsewhere.txt", "elsewhere.txt/inner.txt"),
        ] {
            let test = with_hidden_file_replaced(name, option, by);
            std::fs::write(test.parent().join("ignored"), "*.env\n").unwrap();
            test.git(&["config", "core.excludesFile", "../ignored"]);
            let bench = Bench::new(test).await;
            for local_changes in ["keep", "put_aside"] {
                let answer = bench.try_call("merge.start", merge(local_changes)).await;
                let is_there = bench.text(by).as_deref() == Some(WORK);
                let is_stashed = || {
                    let stashed = format!("stash@{{0}}^3:{by}");
                    bench.stashes() == 1 && bench.test.git(&["show", &stashed]) == WORK.trim_end()
                };
                assert!(is_there || is_stashed(), "{option} {by}: {answer:?}");
            }
        }
    }
}

/// Anche gli altri spostamenti riscrivono quei file.
#[tokio::test]
async fn no_other_move_deletes_what_replaced_a_hidden_file() {
    let commit = |bench: &Bench| bench.test.git(&["rev-parse", "topic"]);
    for option in ["--assume-unchanged", "--skip-worktree"] {
        for (name, by) in [
            ("shared.txt", "shared.txt/secret.env"),
            ("conf/app.ini", "conf"),
        ] {
            for operation in ["branch.switch", "rebase.start", "branch.reset_hard"] {
                let test = with_hidden_file_replaced(name, option, by);
                std::fs::write(test.parent().join("ignored"), "*.env\nconf\n").unwrap();
                test.git(&["config", "core.excludesFile", "../ignored"]);
                let bench = Bench::new(test).await;
                let input = match operation {
                    "branch.switch" => switch_to_topic("keep"),
                    "rebase.start" => rebase_topic("keep"),
                    _ => json!({ "commit": commit(&bench) }),
                };
                let answer = bench.try_call(operation, input).await;
                let now = bench.text(by);
                assert_eq!(
                    now.as_deref(),
                    Some(WORK),
                    "{operation} {option} {by}: {answer:?}"
                );
            }
        }
    }
}

/// Lo stesso, con un file che lì è cambiato e nell'altro branch non c'è più: git lo lascia dov'è, in conflitto.
#[tokio::test]
async fn what_replaced_a_file_in_conflict_is_not_deleted() {
    for option in ["--assume-unchanged", "--skip-worktree"] {
        let test = with_two_stories();
        test.git(&["switch", "--quiet", "topic"]);
        test.git(&["rm", "--quiet", "README.md"]);
        test.commit("Deleted");
        test.git(&["switch", "--quiet", "main"]);
        test.write("README.md", "ours\n");
        test.commit("Changed");
        test.git(&["update-index", option, "README.md"]);
        std::fs::remove_file(test.work_tree().join("README.md")).unwrap();
        test.write("README.md/inner.txt", WORK);
        let bench = Bench::new(test).await;
        let refused = bench.refused("merge.start", merge("keep")).await;
        assert_eq!(refused, ErrorCode::HiddenChangesInTheWay, "{option}");
    }
}

/// Nomi che nessuno dei due branch contiene, o che non sono di un file.
#[tokio::test]
async fn an_ignored_file_is_not_overwritten_by_an_unusual_name() {
    let with_folder_for_a_file = || {
        let test = TestRepository::with_commit();
        test.git(&["switch", "--quiet", "--create", "topic"]);
        test.write("place/inside.txt", "topic\n");
        test.commit("Folder");
        test.git(&["switch", "--quiet", "main"]);
        test.write("place", "main\n");
        test.commit("File");
        (test, "place~HEAD")
    };
    let with_submodule = || {
        let test = TestRepository::with_commit();
        let commit = test.git(&["rev-parse", "HEAD"]);
        test.git(&["switch", "--quiet", "--create", "topic"]);
        let entry = format!("160000,{commit},library");
        test.git(&["update-index", "--add", "--cacheinfo", &entry]);
        test.git(&["commit", "--quiet", "-m", "Submodule"]);
        test.git(&["switch", "--quiet", "main"]);
        let _ = std::fs::remove_dir(test.work_tree().join("library"));
        test.write("main.txt", "main\n");
        test.commit("Main");
        (test, "library")
    };
    for (test, name) in [with_folder_for_a_file(), with_submodule()] {
        test.write(".git/info/exclude", name);
        test.write(name, WORK);
        let bench = Bench::new(test).await;
        let answer = bench.try_call("merge.start", merge("keep")).await;
        // Il primo nome lo inventa git, e senza calcolare prima l'unione non lo si può sapere.
        if name == "library" || bench.started("merge-tree").await > 0 {
            assert_eq!(answer, Err(ErrorCode::FilesInTheWay), "{name}");
            assert_eq!(bench.text(name).unwrap(), WORK, "{name}");
        }
    }
}

/// Le stesse unioni, quando nulla si mette in mezzo.
#[tokio::test]
async fn crossed_merges_are_joined_and_undone() {
    let test = with_crossed_merges(|test| {
        test.write("notes.txt", "a\nb\nc\nd\n");
        test.git(&["add", "notes.txt"]);
    });
    test.write("notes.txt", "TOPIC\nb\nc\nd\n");
    at(&test, 500, &["commit", "--quiet", "--all", "-m", "Changed"]);
    test.git(&["switch", "--quiet", "main"]);
    test.write("main.txt", "main\nMINE\n");
    let bench = Bench::new(test).await;
    let outcome = bench.there_and_back("merge.start", merge("keep")).await;
    assert_eq!(outcome, done(false));
}
