//! File che tornando indietro git coprirebbe in silenzio: ignorati, nascosti o ricreati nel frattempo.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::abandoning::every_operation;
use super::bench::{
    Bench, abandoned, blocked, conflicts, done, rebase_topic as rebase, side, with_conflict,
    with_topic,
};
use super::waiting::stashed;

const MINE: &str = "password=mine\n";

/// Durante la pausa l'utente riscrive il suo `config.env`, che git ha tolto e che ora è ignorato.
async fn recreated_settings(index: usize, end: &str, expected: Value) {
    let test = with_config_no_longer_tracked();
    let (name, mut input) = every_operation(&test)[index].clone();
    input["localChanges"] = json!("keep");
    if name == "rebase.start" {
        // Riapplica proprio quel commit.
        test.git(&["switch", "--quiet", "topic"]);
        input["onto"]["name"] = json!("main");
    }
    let bench = Bench::new(test).await;
    assert_eq!(bench.call(name, input).await, conflicts());
    assert_eq!(bench.text("config.env"), None);
    bench.test.write("config.env", MINE);
    assert_eq!(bench.call(end, json!({})).await, expected);
    assert_eq!(bench.text("config.env").as_deref(), Some(MINE));
}

/// Un file di cui si è chiesto a git di ignorare le modifiche: non compare fra quelle locali.
async fn hidden_change(end: &str, expected: Value) {
    let test = with_conflict();
    test.git(&["update-index", "--assume-unchanged", "README.md"]);
    test.write("README.md", MINE);
    let bench = Bench::new(test).await;
    let outcome = bench.call("rebase.start", rebase("keep")).await;
    assert_eq!(outcome, conflicts());
    assert_eq!(bench.call(end, json!({})).await, expected);
    assert_eq!(bench.text("README.md").as_deref(), Some(MINE));
}

/// Rebase fermo su un commit da modificare (`edit`): ciò che è in stage è tutto dell'utente.
async fn edit_stop(end: &str) -> (Bench, Value) {
    let test = with_topic();
    test.write("main.txt", "main\n");
    test.commit("One");
    test.write("README.md", "first\nof the second commit\n");
    test.commit("Two");
    let bench = Bench::new(test).await;
    let started = std::process::Command::new("git")
        .args(["rebase", "--quiet", "--interactive", "topic"])
        .current_dir(bench.test.work_tree())
        .envs(bench.test.variables())
        .env("GIT_SEQUENCE_EDITOR", "sed -i -e '1s/pick/edit/'")
        .status();
    assert!(started.unwrap().success());
    bench.test.write("README.md", "first\nan hour of work\n");
    let files = json!({ "files": ["README.md"] });
    bench.call("stage.files", files).await;
    let outcome = bench.call(end, json!({})).await;
    (bench, outcome)
}

/// `topic` smette di registrare `config.env` e lo ignora, come si fa quando ci si accorge che contiene
/// delle password. `main` va in conflitto altrove.
fn with_config_no_longer_tracked() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.write("config.env", "password=\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.write(".gitignore", "*.env\n");
    test.git(&["rm", "--quiet", "--cached", "config.env"]);
    test.commit("Stop tracking the settings");
    std::fs::remove_file(test.work_tree().join("config.env")).unwrap();
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    test
}

/// Il commit in corso elimina un file, l'utente ne salva uno nuovo con lo stesso nome e poi salta.
#[tokio::test]
async fn skipping_does_not_cover_a_new_file() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.write("old.txt", "old\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.git(&["rm", "--quiet", "old.txt"]);
    test.commit("Main drops old");
    let bench = Bench::new(test).await;
    assert_eq!(
        bench.call("rebase.start", rebase("keep")).await,
        conflicts()
    );
    bench.test.write("old.txt", "a day of new work\n");
    let outcome = bench.call("paused.skip", json!({})).await;
    assert_eq!(outcome, blocked(&["old.txt"]));
    assert_eq!(bench.text("old.txt").unwrap(), "a day of new work\n");
}

#[tokio::test]
async fn abandoning_a_merge_keeps_an_ignored_file() {
    recreated_settings(0, "paused.abort", blocked(&["config.env"])).await;
}

#[tokio::test]
async fn skipping_a_copy_keeps_an_ignored_file() {
    recreated_settings(2, "paused.skip", blocked(&["config.env"])).await;
}

#[tokio::test]
async fn skipping_in_a_rebase_keeps_an_ignored_file() {
    recreated_settings(1, "paused.skip", blocked(&["config.env"])).await;
}

#[tokio::test]
async fn abandoning_a_rebase_keeps_an_ignored_file() {
    // Dove si torna quel file non è registrato: nessuno lo copre.
    recreated_settings(1, "paused.abort", abandoned(false)).await;
}

#[tokio::test]
async fn abandoning_a_rebase_keeps_hidden_changes() {
    hidden_change("paused.abort", abandoned(false)).await;
}

#[tokio::test]
async fn skipping_in_a_rebase_keeps_hidden_changes() {
    hidden_change("paused.skip", done(false)).await;
}

/// Durante la pausa compare un file ignorato, che un commit successivo del rebase registra.
#[tokio::test]
async fn going_on_does_not_cover_an_ignored_file() {
    let test = with_topic();
    std::fs::write(test.parent().join("ignored"), "*.env\n").unwrap();
    test.git(&["config", "core.excludesFile", "../ignored"]);
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("One");
    test.write("settings.env", "example\n");
    test.git(&["add", "--force", "settings.env"]);
    test.git(&["commit", "--quiet", "--message", "Example settings"]);
    let bench = Bench::new(test).await;
    assert_eq!(
        bench.call("rebase.start", rebase("keep")).await,
        conflicts()
    );
    assert_eq!(bench.text("settings.env"), None);
    bench.test.write("settings.env", MINE);
    bench.call("conflict.choose", side("theirs")).await;
    let refused = bench.try_call("paused.continue", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::FilesInTheWay));
    assert_eq!(bench.text("settings.env").as_deref(), Some(MINE));
}

#[tokio::test]
async fn abandoning_at_an_edit_stop_keeps_staged_work() {
    let (bench, outcome) = edit_stop("paused.abort").await;
    assert_eq!(outcome, abandoned(true));
    assert_eq!(stashed(&bench, "README.md"), "first\nan hour of work");
}

#[tokio::test]
async fn skipping_at_an_edit_stop_keeps_staged_work() {
    let (bench, outcome) = edit_stop("paused.skip").await;
    assert_eq!(outcome, blocked(&["README.md"]));
    let text = bench.text("README.md").unwrap();
    assert_eq!(text, "first\nan hour of work\n");
}

/// Una cartella collegata con delle modifiche che git non mostra (`--assume-unchanged`).
#[tokio::test]
async fn a_linked_folder_with_hidden_changes_is_not_removed() {
    let test = with_topic();
    let bench = Bench::new(test).await;
    let folder = dunce::canonicalize(bench.test.parent())
        .unwrap()
        .join("topic folder");
    let add = json!({ "folder": folder, "branch": { "kind": "local", "name": "topic" } });
    bench.call("worktree.add", add).await;
    let path = folder.to_str().unwrap();
    bench.test.git(&[
        "-C",
        path,
        "update-index",
        "--assume-unchanged",
        "README.md",
    ]);
    std::fs::write(folder.join("README.md"), MINE).unwrap();
    let remove = json!({ "folder": folder });
    let refused = bench.try_call("worktree.remove", remove).await;
    assert_eq!(refused, Err(ErrorCode::WorkTreeHasChanges));
    let readme = std::fs::read_to_string(folder.join("README.md")).unwrap();
    assert_eq!(readme, MINE);
}

/// Il commit in corso smette di registrare `config.env`, uno successivo ricomincia: dove si torna c'è, e lo coprirebbe.
#[tokio::test]
async fn abandoning_a_rebase_does_not_cover_a_file_that_comes_back() {
    let test = TestRepository::with_commit();
    test.write(".gitignore", "*.env\n");
    test.write("shared.txt", "a\nb\n");
    test.write("config.env", "password=\n");
    test.git(&["add", "--force", "config.env"]);
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.git(&["rm", "--quiet", "--cached", "config.env"]);
    test.commit("Stop tracking the settings");
    test.git(&["add", "--force", "config.env"]);
    test.commit("Track them again");
    let bench = Bench::new(test).await;
    let paused = bench.call("rebase.start", rebase("keep")).await;
    assert_eq!(paused, conflicts());
    assert_eq!(bench.text("config.env"), None);
    bench.test.write("config.env", MINE);
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, blocked(&["config.env"]));
    assert_eq!(bench.text("config.env").as_deref(), Some(MINE));
}

/// Dove si torna, al posto della cartella del file c'è un file.
#[tokio::test]
async fn abandoning_a_rebase_does_not_replace_the_folder_of_a_recreated_file() {
    let test = TestRepository::with_commit();
    test.write(".gitignore", "*.env\n");
    test.write("shared.txt", "a\nb\n");
    test.write("place/config.env", "password=\n");
    test.git(&["add", "--force", "place/config.env"]);
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.git(&["rm", "--quiet", "-r", "place"]);
    test.commit("Stop tracking the settings");
    test.write("place", "now a file\n");
    test.commit("A file in place of the folder");
    let bench = Bench::new(test).await;
    let paused = bench.call("rebase.start", rebase("keep")).await;
    assert_eq!(paused, conflicts());
    bench.test.write("place/config.env", MINE);
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, blocked(&["place/config.env"]));
    assert_eq!(bench.text("place/config.env").as_deref(), Some(MINE));
}
