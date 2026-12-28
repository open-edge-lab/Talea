//! Abbandonando torna tutto com'era, qualunque cambiamento porti l'operazione: nessuno è dell'utente.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::{
    Bench, abandoned, conflicts, merge_topic as merge, rebase_topic as rebase, with_conflict,
};

/// Fra la prima e l'ultima riga ce ne sono abbastanza perché le due modifiche si uniscano.
fn text(first: &str, last: &str) -> String {
    format!("{first}\ntwo\nthree\nfour\nfive\nsix\nseven\n{last}\n")
}

/// `topic` cambia file in ogni modo possibile, e va in conflitto solo in `shared.txt`.
fn with_every_change() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    let folder = ["folder/one.txt", "folder/two.txt", "folder/three.txt"];
    for name in ["both.txt", "moved.txt", "removed.txt"]
        .iter()
        .chain(&folder)
    {
        test.write(name, &text(name, "eight"));
    }
    test.write("image.bin", "\0\u{1}first\0");
    test.commit("Base");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.write("both.txt", &text("TOPIC", "eight"));
    test.write("folder/four.txt", "a new file in the folder\n");
    test.write("added.txt", "added\n");
    test.write("image.bin", "\0\u{1}topic\0");
    test.git(&["mv", "moved.txt", "elsewhere.txt"]);
    test.git(&["rm", "--quiet", "removed.txt"]);
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.write("both.txt", &text("both.txt", "MAIN"));
    test.write("moved.txt", &text("moved.txt", "MAIN"));
    test.commit("Main");
    test
}

/// `topic` porta un submodule su un altro commit. Nella cartella resta dov'era.
pub fn with_a_submodule() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.commit("Second");
    let allow = ["-c", "protocol.file.allow=always"];
    let add = ["submodule", "--quiet", "add", "./", "module"];
    test.git(&[&allow[..], &add].concat());
    test.commit("Submodule");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\n");
    test.git(&["-C", "module", "checkout", "--quiet", "HEAD~1"]);
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["-C", "module", "checkout", "--quiet", "-"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    test
}

/// Come chiedere di portare qui `topic`.
pub fn bring_topic(test: &TestRepository, operation: &str) -> Value {
    match operation {
        "merge.start" => merge("keep"),
        "rebase.start" => rebase("keep"),
        _ => json!({ "commit": test.git(&["rev-parse", "topic"]), "localChanges": "keep" }),
    }
}

async fn goes_back(bench: &Bench, before: &[String]) {
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned(false));
    assert_eq!(bench.picture(), before);
}

async fn every_operation_goes_back(prepare: impl Fn() -> TestRepository) {
    for operation in ["merge.start", "commit.cherry_pick", "rebase.start"] {
        let test = prepare();
        let input = bring_topic(&test, operation);
        let bench = Bench::new(test).await;
        let before = bench.picture();
        let outcome = bench.call(operation, input).await;
        assert_eq!(outcome, conflicts(), "{operation}");
        goes_back(&bench, &before).await;
    }
}

#[tokio::test]
async fn every_change_goes_away() {
    every_operation_goes_back(with_every_change).await;
}

/// `main` ha rinominato la cartella in cui `topic` aggiunge un file: git lo porta in quella nuova.
#[tokio::test]
async fn a_file_brought_to_a_renamed_folder_goes_away() {
    let with_a_renamed_folder = || {
        let test = with_every_change();
        test.git(&["mv", "folder", "renamed"]);
        test.commit("Rename");
        test
    };
    every_operation_goes_back(with_a_renamed_folder).await;
}

/// Restando in stage, finirebbe nel commit successivo senza che nessuno se ne accorga.
#[tokio::test]
async fn a_moved_submodule_goes_back() {
    every_operation_goes_back(with_a_submodule).await;
}

/// Con questa strategia git non registra il risultato: contano i nomi dei file.
#[tokio::test]
async fn a_merge_without_a_registered_result_goes_back() {
    let bench = Bench::new(with_a_submodule()).await;
    let before = bench.picture();
    bench.terminal(&["merge", "--strategy=resolve", "topic"]);
    let registered = bench.test.work_tree().join(".git/AUTO_MERGE");
    assert!(!registered.exists());
    assert_ne!(bench.picture(), before);
    goes_back(&bench, &before).await;
}

/// I due branch si sono già uniti in tutte e due le direzioni, poi `topic` ha tolto una modifica di `main`: gli
/// antenati comuni sono due, e guardandone uno solo quel file sembra non c'entrare.
#[tokio::test]
async fn a_merge_after_crossed_merges_goes_back() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\n");
    test.write("feature.txt", "off\n");
    test.commit_at("Base", 1_700_000_000);
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("topic.txt", "topic\n");
    test.commit_at("On topic", 1_700_000_200);
    test.git(&["switch", "--quiet", "main"]);
    test.write("feature.txt", "on\n");
    test.commit_at("On main", 1_700_000_100);
    let [main, topic] = ["main", "topic"].map(|name| test.git(&["rev-parse", name]));
    test.git(&["merge", "--quiet", "--no-edit", &topic]);
    test.git(&["switch", "--quiet", "topic"]);
    test.git(&["merge", "--quiet", "--no-edit", &main]);
    test.write("feature.txt", "off\n");
    test.write("shared.txt", "TOPIC\nb\n");
    test.commit("Turn it off");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    let bases = test.git(&["merge-base", "--all", "main", "topic"]);
    assert_eq!(bases.lines().count(), 2);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    goes_back(&bench, &before).await;
}

/// Due storie senza un commit in comune, unite dal terminale.
#[tokio::test]
async fn a_merge_of_unrelated_histories_goes_back() {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "MAIN\n");
    test.commit("Main");
    test.git(&["switch", "--quiet", "--orphan", "topic"]);
    test.write("shared.txt", "TOPIC\n");
    test.write("library/one.txt", "one\n");
    test.commit("Library");
    test.write("library/two.txt", "two\n");
    test.commit("More");
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.terminal(&["merge", "--allow-unrelated-histories", "topic"]);
    assert_eq!(
        bench.text("library/one.txt").as_deref(),
        Some("one\n"),
        "nothing was merged"
    );
    goes_back(&bench, &before).await;
}

/// L'unione cambia anche file che con uno sparse checkout non sono sul disco.
#[tokio::test]
async fn a_merge_in_a_sparse_checkout_goes_back() {
    let test = TestRepository::with_commit();
    test.write("in/shared.txt", "a\nb\n");
    for name in ["in/other.txt", "out/file.txt", "out/gone.txt"] {
        test.write(name, "first\n");
    }
    test.commit("Folders");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("in/shared.txt", "TOPIC\nb\n");
    for name in ["in/other.txt", "out/file.txt", "out/new.txt"] {
        test.write(name, "topic\n");
    }
    test.git(&["rm", "--quiet", "out/gone.txt"]);
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("in/shared.txt", "MAIN\nb\n");
    test.commit("Main");
    test.git(&["sparse-checkout", "set", "in"]);
    let bench = Bench::new(test).await;
    let before = bench.picture();
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    goes_back(&bench, &before).await;
}

/// Un rebase interattivo fermo in mezzo a dei `fixup`: il commit già unito lo ha creato lui, non l'utente.
#[tokio::test]
async fn a_half_done_fixup_is_not_a_commit_of_the_user() {
    let test = with_conflict();
    test.git(&["reset", "--quiet", "--hard", "HEAD~1"]);
    for content in ["one\n", "one, better\n"] {
        test.write("one.txt", content);
        test.commit(content.trim_end());
    }
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Conflict");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let editor = "sequence.editor=sed -i -e '2,3s/^pick/fixup/'";
    bench.terminal(&["-c", editor, "rebase", "--interactive", "topic"]);
    assert_eq!(bench.status().await["paused"]["kind"], "rebase");
    goes_back(&bench, &before).await;
    assert_eq!(bench.next_undo().await, Value::Null);
}

/// Durante la pausa lo stesso branch si apre anche altrove: di solito git non lo permette, ma si può insistere.
#[tokio::test]
async fn a_rebase_goes_back_to_a_branch_that_is_also_open_elsewhere() {
    let bench = Bench::new(with_conflict()).await;
    let before = bench.picture();
    assert_eq!(
        bench.call("rebase.start", rebase("keep")).await,
        conflicts()
    );
    let elsewhere = [
        "worktree",
        "add",
        "--quiet",
        "--force",
        "../elsewhere",
        "main",
    ];
    bench.terminal(&elsewhere);
    goes_back(&bench, &before).await;
}
