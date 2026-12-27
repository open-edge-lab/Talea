//! Unioni che non partono, o che non riescono. Dalla versione 2.38 `git merge` torna indietro con `reset --hard` e
//! riprende le modifiche da uno stash: ciò che uno stash non contiene sparirebbe.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, blocked, done, merge_topic as merge, rebase_topic, with_topic, with_two_stories,
};
use super::trust::switch_to_topic;

/// `topic` e `main` sono andati avanti, e sul disco c'è una cartella al posto di `shared.txt`.
fn with_folder_in_place_of_a_file() -> TestRepository {
    let test = with_two_stories();
    std::fs::remove_file(test.work_tree().join("shared.txt")).unwrap();
    test.write("shared.txt/inner.txt", "an hour of work\n");
    test
}

/// Modifica nascosta a git, in un file che `topic` cambia.
fn with_hidden_change(option: &str) -> TestRepository {
    let test = with_two_stories();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    test.git(&["update-index", option, "shared.txt"]);
    test
}

/// Unioni avviate da Talea, come le mostra il log dei comandi.
async fn started_merges(bench: &Bench) -> usize {
    let commands = bench.call("commands.read", json!({ "after": 0 })).await;
    let commands = commands["commands"].as_array().unwrap().iter();
    let merges = commands.filter(|command| command["arguments"][0] == "merge");
    merges.count()
}

const HIDING: [&str; 2] = ["--assume-unchanged", "--skip-worktree"];

#[tokio::test]
async fn a_folder_in_place_of_a_file_is_not_deleted() {
    let bench = Bench::new(with_folder_in_place_of_a_file()).await;
    let before = bench.picture();

    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome, blocked(&["shared.txt"]));
    assert_eq!(bench.picture(), before);
    assert_eq!(started_merges(&bench).await, 0);

    let outcome = bench.call("merge.start", merge("put_aside")).await;
    assert_eq!(outcome, done(true), "both changed that file");
    let stashed = bench
        .test
        .git(&["show", "stash@{0}^3:shared.txt/inner.txt"]);
    assert_eq!(stashed, "an hour of work");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Ciò che c'è in quella cartella non si può mettere da parte: né dei file ignorati, né un altro repository.
#[tokio::test]
async fn what_cannot_be_put_aside_is_not_deleted() {
    for inside in ["shared.txt/secret.env", "shared.txt/nested/work.txt"] {
        let test = with_two_stories();
        std::fs::write(test.parent().join("ignored"), "*.env\n").unwrap();
        test.git(&["config", "core.excludesFile", "../ignored"]);
        std::fs::remove_file(test.work_tree().join("shared.txt")).unwrap();
        test.write(inside, "an hour of work\n");
        if inside.contains("nested") {
            test.git(&["init", "--quiet", "shared.txt/nested"]);
        }
        let bench = Bench::new(test).await;
        let before = bench.picture();
        let outcome = bench.call("merge.start", merge("keep")).await;
        assert_eq!(outcome, blocked(&["shared.txt"]), "{inside}");
        let refused = bench.refused("merge.start", merge("put_aside")).await;
        assert_eq!(refused, ErrorCode::FileObstructed, "{inside}");
        assert_eq!(bench.picture(), before, "{inside}");
        assert_eq!(bench.text(inside).unwrap(), "an hour of work\n");
        assert_eq!(started_merges(&bench).await, 0, "{inside}");
    }
}

/// Se il branch contiene già tutto non c'è nulla da mettere da parte, qualunque cosa ci sia in stage.
#[tokio::test]
async fn staged_changes_do_not_matter_when_there_is_nothing_to_merge() {
    let test = with_two_stories();
    test.git(&["merge", "--quiet", "--no-edit", "topic"]);
    staged_elsewhere(&test);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome, json!({ "kind": "unchanged" }));
    assert_eq!(bench.picture(), before);
}

#[tokio::test]
async fn hidden_changes_are_not_overwritten() {
    for option in HIDING {
        let bench = Bench::new(with_hidden_change(option)).await;
        let before = (bench.picture(), bench.test.git(&["ls-files", "-v"]));
        for local_changes in ["keep", "put_aside"] {
            for (operation, input) in [
                ("merge.start", merge(local_changes)),
                ("branch.switch", switch_to_topic(local_changes)),
                ("rebase.start", rebase_topic(local_changes)),
                (
                    "branch.reset_hard",
                    json!({ "commit": bench.test.git(&["rev-parse", "topic"]) }),
                ),
            ] {
                let refused = bench.try_call(operation, input).await;
                let expected = Err(ErrorCode::HiddenChangesInTheWay);
                assert_eq!(refused, expected, "{operation} {option} {local_changes}");
                let after = (bench.picture(), bench.test.git(&["ls-files", "-v"]));
                assert_eq!(after, before, "{operation} {option} {local_changes}");
            }
        }
        assert_eq!(started_merges(&bench).await, 0);
    }
}

/// Lo stesso, quando al branch basta avanzare.
#[tokio::test]
async fn a_fast_forward_does_not_overwrite_hidden_changes() {
    for option in HIDING {
        let test = with_topic();
        test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
        test.git(&["update-index", option, "shared.txt"]);
        let bench = Bench::new(test).await;
        for local_changes in ["keep", "put_aside"] {
            let refused = bench.refused("merge.fast_forward", merge(local_changes));
            assert_eq!(refused.await, ErrorCode::HiddenChangesInTheWay, "{option}");
        }
    }
}

/// Un file nascosto che l'unione non tocca non deve impedirla: di solito è una configurazione del proprio computer.
#[tokio::test]
async fn hidden_changes_elsewhere_do_not_stop_a_merge() {
    for option in HIDING {
        let test = with_two_stories();
        test.write("README.md", "MINE\n");
        test.git(&["update-index", option, "README.md"]);
        let bench = Bench::new(test).await;
        let outcome = bench.there_and_back("merge.start", merge("keep")).await;
        assert_eq!(outcome, done(false), "{option}");
        assert_eq!(bench.text("README.md").unwrap(), "MINE\n");
    }
}

/// Una modifica locale, e il file che riguarda.
type Change = (fn(&TestRepository), &'static str);

fn staged_elsewhere(test: &TestRepository) {
    test.write("README.md", "mine\n");
    test.git(&["add", "README.md"]);
}

fn announced(test: &TestRepository) {
    test.write("new.txt", "mine\n");
    test.git(&["add", "--intent-to-add", "new.txt"]);
}

fn same_file(test: &TestRepository) {
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nmine\n");
}

/// Git si rifiuterebbe comunque. Saperlo prima evita che torni indietro da sé, e fa risparmiare un tentativo.
#[tokio::test]
async fn git_is_not_started_to_be_refused() {
    let cases: [Change; 3] = [
        (staged_elsewhere, "README.md"),
        (announced, "new.txt"),
        (same_file, "shared.txt"),
    ];
    for (change, name) in cases {
        let test = with_two_stories();
        change(&test);
        let bench = Bench::new(test).await;
        let before = bench.picture();
        let outcome = bench.call("merge.start", merge("keep")).await;
        assert_eq!(outcome, blocked(&[name]));
        assert_eq!(bench.picture(), before, "{name}");
        assert_eq!(started_merges(&bench).await, 0, "{name}");
        let outcome = bench.call("merge.start", merge("put_aside")).await;
        assert_eq!(outcome, done(false), "{name}");
        assert!(bench.text(name).unwrap().contains("mine"), "{name}");
    }
}

/// Un file che ha preso un altro nome, e che il collega ha cambiato con quello di prima.
#[tokio::test]
async fn a_renamed_file_is_in_the_way_with_its_new_name() {
    let test = with_two_stories();
    test.git(&["mv", "shared.txt", "renamed.txt"]);
    test.commit("Renamed");
    test.write("renamed.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome, blocked(&["renamed.txt"]));
    let outcome = bench.call("merge.start", merge("put_aside")).await;
    assert_eq!(outcome, done(false));
    let merged = bench.text("renamed.txt").unwrap();
    assert_eq!(merged, "TOPIC\nb\nc\nd\ne\nf\ng\nMINE\n");
}

/// Ciò che l'utente ha cambiato in un commit suo, e poi ancora, non riguarda un'unione che non lo tocca.
#[tokio::test]
async fn changes_to_a_file_of_ones_own_commits_stay_where_they_are() {
    let test = with_two_stories();
    test.write("main.txt", "main, and more\n");
    let bench = Bench::new(test).await;
    let outcome = bench.there_and_back("merge.start", merge("keep")).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.text("main.txt").unwrap(), "main, and more\n");
    let next: Value = bench.next_undo().await;
    assert_eq!(next, Value::Null);
}

/// Un altro programma tiene aperto un file da sostituire: git si ferma a metà, e in un'unione torna indietro da sé.
#[cfg(windows)]
#[tokio::test]
async fn what_fails_halfway_deletes_nothing() {
    for (operation, local_changes) in [
        ("merge.start", "keep"),
        ("merge.start", "put_aside"),
        ("rebase.start", "put_aside"),
        ("branch.switch", "keep"),
        ("commit.cherry_pick", "keep"),
    ] {
        let test = with_two_stories();
        // Fine riga diversi: passando da uno stash diventerebbero tutti uguali.
        test.git(&["config", "core.autocrlf", "true"]);
        test.write("README.md", "mine\r\nwith\nmixed endings\r\n");
        test.write("local.txt", "one\n");
        test.commit("Local");
        test.git(&["switch", "--quiet", "topic"]);
        test.git(&[
            "checkout",
            "--quiet",
            "main",
            "--",
            "README.md",
            "local.txt",
        ]);
        test.commit("The same");
        test.git(&["switch", "--quiet", "main"]);
        test.write("README.md", "mine\r\nwith\nmixed endings, again\r\n");
        test.write("local.txt", "MINE\n");
        test.git(&["update-index", "--assume-unchanged", "local.txt"]);
        let input = match operation {
            "merge.start" => merge(local_changes),
            "rebase.start" => rebase_topic(local_changes),
            "branch.switch" => switch_to_topic(local_changes),
            _ => {
                json!({ "commit": test.git(&["rev-parse", "topic~1"]), "localChanges": local_changes })
            }
        };
        let bench = Bench::new(test).await;
        let before = (bench.picture(), bench.test.git(&["ls-files", "-v"]));
        let held = bench.hold("shared.txt");
        let refused = bench.try_call(operation, input).await;
        assert!(refused.is_err(), "{operation} {local_changes}: {refused:?}");
        drop(held);
        let after = (bench.picture(), bench.test.git(&["ls-files", "-v"]));
        assert_eq!(after, before, "{operation} {local_changes}");
    }
}
