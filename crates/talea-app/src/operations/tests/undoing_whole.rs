//! Annulla riesce per intero, o non cambia nulla e si può riprovare.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{
    Bench, abandoned, conflicts, done, merge_topic as merge, with_conflict, with_topic,
    with_two_stories,
};

/// Annulla la creazione di un branch, dopo che delle modifiche erano state messe da parte e riprese.
async fn undo_of_a_new_branch(test: TestRepository) {
    let topic = test.git(&["rev-parse", "topic"]);
    // Una modifica d'intralcio, che poi torna senza conflitti.
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    let input = json!({ "name": "fresh", "start": topic, "switch": "put_aside" });
    assert_eq!(
        bench.there_and_back("branch.create", input).await,
        done(false)
    );
}

/// Un percorso più lungo di 260 caratteri, con `core.longpaths` come chiede Git for Windows.
async fn long_name(name: &str) {
    let test = TestRepository::with_commit();
    test.git(&["config", "core.longpaths", "true"]);
    test.write(name, "first\n");
    test.commit("Long");
    test.write(name, "an hour of work\n");
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let input = json!({ "files": [name] });
    bench.there_and_back("discard.files", input).await;
    assert_eq!(bench.text(name).unwrap(), "an hour of work\n");
}

/// Il ritorno ha tre passi: lasciare il branch nuovo, eliminarlo, rimettere le modifiche. Il terzo non
/// riesce, perché `README.md` è aperto in un altro programma.
#[cfg(windows)]
#[tokio::test]
async fn a_failed_undo_leaves_the_new_branch() {
    let test = with_topic();
    test.write("shared.txt", "MINE\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("README.md", "mine\n");
    let topic = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    let input = json!({ "name": "fresh", "start": topic, "switch": "put_aside" });
    assert_eq!(bench.call("branch.create", input).await, done(true));
    let held = bench.hold("README.md");
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::FileNotWritable);
    drop(held);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
}

/// Fra le modifiche c'è un file diventato una cartella.
#[tokio::test]
async fn a_new_branch_with_a_file_turned_into_a_folder() {
    let test = with_topic();
    std::fs::remove_file(test.work_tree().join("README.md")).unwrap();
    test.write("README.md/part.md", "part\n");
    undo_of_a_new_branch(test).await;
}

/// Fra le modifiche c'è un file con un percorso lungo.
#[tokio::test]
async fn a_new_branch_with_a_long_name() {
    let folder = "a-folder-with-a-rather-long-name-as-in-java-or-node-projects";
    let name = format!("{folder}/{folder}/{folder}/{folder}/file-with-a-long-name.txt");
    let test = with_topic();
    test.git(&["config", "core.longpaths", "true"]);
    test.git(&["switch", "--quiet", "topic"]);
    test.write(&name, "first\n");
    test.commit("Long");
    test.git(&["switch", "--quiet", "main"]);
    test.write(&name, "first\n");
    test.commit("Long");
    test.write(&name, "mine\n");
    undo_of_a_new_branch(test).await;
}

/// Lo stesso dopo un rebase che ha spostato anche `middle` (`rebase.updateRefs`).
#[cfg(windows)]
#[tokio::test]
async fn a_failed_undo_of_a_rebase_moves_no_branch() {
    use super::bench::rebase_topic as rebase;

    let test = with_two_stories();
    test.git(&["branch", "middle"]);
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nTOP\n");
    test.commit("Top");
    test.git(&["config", "rebase.updateRefs", "true"]);
    // La prima riga è in conflitto con `topic`: le modifiche restano nello stash.
    test.write("shared.txt", "MINE\nb\nc\nd\ne\nf\ng\nTOP\n");
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let outcome = bench.call("rebase.start", rebase("put_aside")).await;
    assert_eq!(outcome, done(true));
    let held = bench.hold("README.md");
    let refused = bench.refused("undo.last", json!({})).await;
    assert_eq!(refused, ErrorCode::FileNotWritable);
    drop(held);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Un altro programma prenota lo stage appena il branch si sposta: dopo non resta più nulla da fare.
#[tokio::test]
async fn the_branch_moves_after_the_stage() {
    let test = with_two_stories();
    let target = test.git(&["rev-parse", "main~1"]);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench
        .call("branch.reset", json!({ "commit": target }))
        .await;
    // Appena il branch si sposta, qualcuno crea `index.lock`, come farebbe un editor che legge lo stato.
    let script = "if [ \"$1\" = committed ]; then touch .git/index.lock; fi; exit 0";
    bench.user_hook("reference-transaction", script);
    bench.call("undo.last", json!({})).await;
    let _ = std::fs::remove_file(bench.test.work_tree().join(".git/index.lock"));
    assert_eq!(bench.picture(), before);
}

/// Annullare l'apertura di una cartella la elimina, ma non insieme a dei file che nessun commit contiene.
#[tokio::test]
async fn ignored_files_of_another_folder_stay() {
    let test = with_topic();
    test.write(".gitignore", "*.env\n");
    test.commit("Ignore");
    test.git(&["branch", "--force", "topic"]);
    let bench = Bench::new(test).await;
    let folder = dunce::canonicalize(bench.test.parent())
        .unwrap()
        .join("topic folder");
    let add = json!({ "folder": folder, "branch": { "kind": "local", "name": "topic" } });
    bench.call("worktree.add", add).await;
    std::fs::write(folder.join("settings.env"), "password=mine\n").unwrap();
    let refused = bench.try_call("undo.last", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::UndoBlocked));
    std::fs::remove_file(folder.join("settings.env")).unwrap();
    bench.call("undo.last", json!({})).await;
    assert!(!folder.exists());
}

#[tokio::test]
async fn long_names_are_put_back() {
    let folder = "a-folder-with-a-rather-long-name-as-in-java-or-node-projects";
    long_name(&format!(
        "{folder}/{folder}/{folder}/{folder}/file-with-a-long-name.txt"
    ))
    .await;
}

/// Lo stesso per un'operazione che mette da parte le modifiche e poi non riesce.
#[tokio::test]
async fn work_with_long_names_is_given_back() {
    let folder = "a-folder-with-a-rather-long-name-as-in-java-or-node-projects";
    let name = format!("{folder}/{folder}/{folder}/{folder}/file-with-a-long-name.txt");
    let test = with_conflict();
    test.git(&["config", "core.longpaths", "true"]);
    test.write(&name, "first\n");
    test.commit("Long");
    test.write(&name, "an hour of work\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    assert_eq!(
        bench.call("merge.start", merge("put_aside")).await,
        conflicts()
    );
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned(false));
    assert_eq!(bench.picture(), before);
}

/// Annullare un commit di tutto: prima lo stage era vuoto.
#[tokio::test]
async fn a_commit_of_everything_empties_the_stage() {
    let test = TestRepository::with_commit();
    test.write("README.md", "changed\n");
    test.write("new.txt", "new\n");
    let bench = Bench::new(test).await;
    let input = json!({ "message": "All", "files": ["README.md", "new.txt"] });
    bench.there_and_back("commit.create", input).await;
}
