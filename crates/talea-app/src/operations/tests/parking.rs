//! Modifiche messe da parte: tornano tutte, o restano nello stash e l'utente lo sa.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, blocked, done, merge_topic as merge, side, with_conflict, with_topic, with_two_stories,
};
use super::trust::switch_to_topic;
use super::waiting::stashed;

/// `topic` aggiunge un file `build`. Sul disco c'è una cartella con quel nome, che contiene un file nuovo e uno
/// ignorato: il primo si mette da parte, il secondo no.
#[tokio::test]
async fn ignored_files_of_a_folder_in_the_way_stay() {
    for (operation, input) in [
        ("merge.start", merge("put_aside")),
        ("branch.switch", switch_to_topic("put_aside")),
    ] {
        let test = TestRepository::with_commit();
        std::fs::write(test.parent().join("ignored"), "*.env\n").unwrap();
        test.git(&["config", "core.excludesFile", "../ignored"]);
        test.git(&["switch", "--quiet", "--create", "topic"]);
        test.write("build", "#!/bin/sh\n");
        test.commit("Build script");
        test.git(&["switch", "--quiet", "main"]);
        test.write("main.txt", "main\n");
        test.commit("Main");
        test.write("build/notes.txt", "notes\n");
        test.write("build/settings.env", "password=mine\n");
        let bench = Bench::new(test).await;
        let refused = bench.refused(operation, input).await;
        assert_eq!(refused, ErrorCode::FilesInTheWay, "{operation}");
        assert_eq!(bench.stashes(), 0, "{operation}");
    }
}

/// Un submodule fermo su un altro commit, come dopo un aggiornamento senza `submodule update`.
#[tokio::test]
async fn a_submodule_on_another_commit_does_not_hold_them_back() {
    let test = with_two_stories();
    let allow = ["-c", "protocol.file.allow=always"];
    let add = [&allow[..], &["submodule", "--quiet", "add", "./", "module"]].concat();
    test.git(&add);
    test.commit("Submodule");
    test.git(&["switch", "--quiet", "topic"]);
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["-C", "module", "checkout", "--quiet", "HEAD~1"]);
    test.write("README.md", "mine\n");
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let outcome = bench.try_call("merge.start", merge("put_aside")).await;
    assert_eq!(outcome, Ok(done(false)));
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Ciò che era in stage, diverso da ciò che c'è nel file, dopo un'operazione riuscita.
#[tokio::test]
async fn a_staged_version_is_not_lost_in_silence() {
    let test = with_topic();
    test.git(&["switch", "--quiet", "topic"]);
    // `topic` cambia anche la riga 6: vicino alla riga in stage, ma non sulla stessa.
    test.write("shared.txt", "TOPIC\nb\nc\nd\ne\nF\ng\nh\n");
    test.commit("Near");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nready to commit\n");
    test.git(&["add", "shared.txt"]);
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nan experiment\n");
    let bench = Bench::new(test).await;
    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    assert_eq!(outcome, done(true));
    let staged = bench.test.git(&["show", "stash@{0}^2:shared.txt"]);
    assert!(staged.ends_with("ready to commit"), "{staged}");
}

/// Un file nuovo con i fine riga di Unix, e `core.autocrlf` come lo imposta Git for Windows.
#[tokio::test]
async fn new_files_keep_their_line_endings() {
    let test = with_topic();
    test.git(&["config", "core.autocrlf", "true"]);
    test.write("run.sh", "#!/bin/sh\necho hello\n");
    let bench = Bench::new(test).await;
    let input = switch_to_topic("put_aside");
    assert_eq!(bench.call("branch.switch", input).await, done(false));
    assert_eq!(bench.text("run.sh").unwrap(), "#!/bin/sh\necho hello\n");
}

/// L'appunto non si riesce a scrivere, per esempio perché un antivirus tiene occupato il file.
#[tokio::test]
async fn they_come_back_even_without_the_note() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    std::fs::create_dir(test.work_tree().join(".git/talea-waiting-stashes")).unwrap();
    let bench = Bench::new(test).await;
    bench.call("merge.start", merge("put_aside")).await;
    bench.call("conflict.choose", side("ours")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
    assert_eq!(bench.stashes(), 0);
}

/// Un branch senza commit, con un file ignorato rimasto sul disco.
#[tokio::test]
async fn a_copy_on_a_new_history_keeps_ignored_files() {
    let test = with_topic();
    std::fs::write(test.parent().join("ignored"), "*.env\n").unwrap();
    test.git(&["config", "core.excludesFile", "../ignored"]);
    test.git(&["switch", "--quiet", "topic"]);
    test.write("settings.env", "example\n");
    test.git(&["add", "--force", "settings.env"]);
    test.git(&["commit", "--quiet", "--message", "Example settings"]);
    let topic = test.git(&["rev-parse", "topic"]);
    test.git(&["switch", "--quiet", "--orphan", "fresh"]);
    test.write("settings.env", "password=mine\n");
    let bench = Bench::new(test).await;
    let input = json!({ "commit": topic, "localChanges": "keep" });
    let refused = bench.try_call("commit.cherry_pick", input).await;
    assert_eq!(refused, Err(ErrorCode::FilesInTheWay));
    assert_eq!(bench.text("settings.env").unwrap(), "password=mine\n");
    // Senza quel file si può fare.
    std::fs::remove_file(bench.test.work_tree().join("settings.env")).unwrap();
    let input = json!({ "commit": topic, "localChanges": "keep" });
    assert_eq!(bench.call("commit.cherry_pick", input).await, done(false));
    assert_eq!(bench.text("settings.env").unwrap(), "example\n");
}

/// Un file di sola lettura.
#[tokio::test]
async fn read_only_files_come_back() {
    let test = with_two_stories();
    test.write("new.txt", "new\n");
    test.write("README.md", "mine\n");
    for name in ["new.txt", "README.md"] {
        let file = test.work_tree().join(name);
        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).unwrap();
    }
    let bench = Bench::new(test).await;
    let outcome = bench
        .there_and_back("merge.start", merge("put_aside"))
        .await;
    assert_eq!(outcome, done(false));
}

/// Un submodule appena aggiunto e in stage.
#[tokio::test]
async fn a_new_submodule_stays_where_it_is() {
    let test = with_two_stories();
    let allow = ["-c", "protocol.file.allow=always"];
    let add = [&allow[..], &["submodule", "--quiet", "add", "./", "module"]].concat();
    test.git(&add);
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    let before = bench.test.git(&["status", "--porcelain"]);
    let outcome = bench.try_call("merge.start", merge("put_aside")).await;
    let after = bench.test.git(&["status", "--porcelain"]);
    assert_eq!(outcome, Ok(done(false)));
    assert_eq!(after, before);
}

/// Con le cartelle rinominate seguite, un hook rifiuta l'unione: non deve restare nulla.
#[tokio::test]
async fn a_refused_merge_leaves_nothing_in_a_renamed_folder() {
    let test = TestRepository::with_commit();
    for name in ["one", "two", "three"] {
        test.write(
            &format!("old/{name}.txt"),
            &format!("{name}\nof\nmany\nlines\n"),
        );
    }
    test.commit("Folder");
    test.git(&["config", "merge.directoryRenames", "true"]);
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("old/four.txt", "four\n");
    test.commit("Four");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["mv", "old", "new"]);
    test.commit("Rename");
    let bench = Bench::new(test).await;
    bench.user_hook("pre-merge-commit", "echo no >&2; exit 1");
    let before = bench.picture();
    let outcome = bench.call("merge.start", merge("keep")).await;
    assert_eq!(outcome["kind"], "refused");
    assert_eq!(bench.picture(), before);
}

/// Un file nuovo uguale a quello in arrivo.
#[tokio::test]
async fn a_new_file_equal_to_the_arriving_one() {
    let test = with_two_stories();
    test.write("topic.txt", "topic\n");
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let first = bench.call("merge.start", merge("keep")).await;
    assert_eq!(first, blocked(&["topic.txt"]));
    let outcome = bench.call("merge.start", merge("put_aside")).await;
    assert_eq!(outcome, done(true));
    assert_eq!(stashed(&bench, "README.md"), "mine");
}

/// I nomi dei file di una cartella eliminata, tutti insieme, non stanno in un comando di Windows.
#[tokio::test]
async fn a_big_deleted_folder_comes_back() {
    const FOLDER: &str = "packages/a-component-with-a-long-name/generated-files";
    let test = TestRepository::with_commit();
    for number in 0..600 {
        test.write(&format!("{FOLDER}/file-{number}.txt"), "text\n");
    }
    test.commit("Folder");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    std::fs::remove_dir_all(test.work_tree().join(FOLDER)).unwrap();
    let bench = Bench::new(test).await;
    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    assert_eq!(outcome, done(false));
    let status = bench.test.git(&["status", "--porcelain"]);
    assert_eq!(
        status.lines().filter(|line| line.contains(FOLDER)).count(),
        600
    );
}
