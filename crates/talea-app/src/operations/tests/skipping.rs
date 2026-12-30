//! Saltare il commit su cui un'operazione si è fermata: che cosa resta di lui, e di ciò che ci si è scritto sopra.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::{
    Bench, abandoned, conflicts, done, rebase_topic as rebase, side, with_conflict, with_topic,
};

const BY_HAND: &str = "MAIN AND TOPIC\nb\n";

/// `main` contiene un'unione, che rifatta su `topic` va in conflitto. È il suo ultimo commit.
fn with_a_merge_to_redo() -> TestRepository {
    let test = with_topic();
    test.git(&["switch", "--quiet", "--create", "feature", "main"]);
    test.write("shared.txt", "FEATURE\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("feature.txt", "feature\n");
    test.commit("Feature");
    test.git(&["switch", "--quiet", "main"]);
    test.write("mine.txt", "mine\n");
    test.commit("Mine");
    test.git(&["merge", "--quiet", "--no-edit", "feature"]);
    test
}

/// Finito il rebase, dell'unione saltata non deve restare nulla: sembrerebbe da concludere, senza niente dentro, e per
/// git `feature` risulterebbe già unito.
#[tokio::test]
async fn a_merge_that_was_skipped_is_not_left_to_conclude() {
    let bench = Bench::new(with_a_merge_to_redo()).await;
    bench.terminal(&["rebase", "--quiet", "--rebase-merges", "topic"]);
    assert_eq!(bench.status().await["paused"]["kind"], "rebase");
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    assert_eq!(bench.status().await["paused"], Value::Null);
    assert!(!bench.test.work_tree().join(".git/MERGE_HEAD").exists());
    assert_eq!(bench.subjects(), "Mine, Topic, Second, First commit");
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
}

/// Con `rerere` git ricorda come si è risolto un conflitto. Rinunciare al commit non è una soluzione: la prossima volta
/// la mia riga sparirebbe da sola.
#[tokio::test]
async fn skipping_teaches_nothing_to_git() {
    let test = with_conflict();
    test.write("last.txt", "last\n");
    test.commit("Last");
    test.git(&["config", "rerere.enabled", "true"]);
    let bench = Bench::new(test).await;
    let start = bench.test.git(&["rev-parse", "main"]);
    bench.call("rebase.start", rebase("keep")).await;
    let shown = bench.text("shared.txt").unwrap();
    assert!(shown.contains("<<<<<<<"));
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    bench.terminal(&["reset", "--quiet", "--hard", &start]);
    let again = bench.call("rebase.start", rebase("keep")).await;
    assert_eq!(again, conflicts());
    assert_eq!(bench.text("shared.txt").unwrap(), shown);
}

/// Ciò che si è scritto a mano in un conflitto non si butta: resta in uno stash, come abbandonando.
#[tokio::test]
async fn what_was_written_on_a_conflict_is_kept() {
    let test = with_conflict();
    test.write("last.txt", "last\n");
    test.commit("Last");
    let copy = json!({ "commit": test.git(&["rev-parse", "topic"]), "localChanges": "keep" });
    let bench = Bench::new(test).await;
    for (operation, input) in [
        ("commit.cherry_pick", copy),
        ("rebase.start", rebase("keep")),
    ] {
        assert_eq!(bench.call(operation, input).await, conflicts());
        bench.test.write("shared.txt", BY_HAND);
        bench.call("paused.skip", json!({})).await;
        assert_eq!(bench.status().await["paused"], Value::Null, "{operation}");
        assert_eq!(bench.taken_from_stash("shared.txt"), BY_HAND.trim_end());
        assert_eq!(bench.stashes(), 0, "{operation}");
        assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    }
}

/// Correzioni (`fixup!`) che `git rebase --autosquash` riporta accanto al loro commit, e che lì vanno in conflitto: per
/// git quel commit si sta già modificando, ma ciò che c'è in stage lo ha portato il rebase.
async fn stopped_at_a_fixup() -> (Bench, Vec<String>) {
    let test = with_topic();
    test.write("one.txt", "one\n");
    test.commit("One");
    test.write("shared.txt", "TWO\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Two");
    test.write("shared.txt", "THREE\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("one.txt", "one, corrected\n");
    test.write("new.txt", "new\n");
    test.commit("fixup! One");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    let started = std::process::Command::new("git")
        .args([
            "rebase",
            "--quiet",
            "--interactive",
            "--autosquash",
            "HEAD~3",
        ])
        .current_dir(bench.test.work_tree())
        .envs(bench.test.variables())
        .env("GIT_SEQUENCE_EDITOR", ":")
        .status();
    assert!(!started.unwrap().success());
    let status = bench.status().await;
    assert_eq!(status["conflicted"][0]["path"], "shared.txt");
    assert_eq!(status["staged"].as_array().unwrap().len(), 2);
    (bench, before)
}

#[tokio::test]
async fn a_correction_in_conflict_belongs_to_the_rebase() {
    let (bench, before) = stopped_at_a_fixup().await;
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.stashes(), 0);

    let (bench, _) = stopped_at_a_fixup().await;
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Two, One, Second, First commit");
    assert_eq!(bench.text("one.txt").unwrap(), "one\n");
    assert_eq!(bench.text("new.txt"), None);
}

/// Il terminale ha fermato il rebase su `Last`, prima ancora di cominciarlo: nella cartella c'era già un file con quel
/// nome. Poi l'utente lo toglie.
async fn stopped_before_the_last_commit() -> (Bench, Vec<String>) {
    let test = with_conflict();
    test.write("last.txt", "last\n");
    test.commit("Last");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.terminal(&["rebase", "--quiet", "topic"]);
    bench.call("conflict.choose", side("theirs")).await;
    bench.test.write("last.txt", "in the way\n");
    bench.terminal(&["rebase", "--continue"]);
    std::fs::remove_file(bench.test.work_tree().join("last.txt")).unwrap();
    assert_eq!(bench.status().await["paused"]["kind"], "rebase");
    assert_eq!(bench.subjects(), "Main, Topic, Second, First commit");
    (bench, before)
}

/// Git lo riproverebbe comunque, anche con `git rebase --skip`.
#[tokio::test]
async fn a_commit_that_never_started_can_be_skipped() {
    let (bench, before) = stopped_before_the_last_commit().await;
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Main, Topic, Second, First commit");
    assert_eq!(bench.text("last.txt"), None);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Continuando nasce adesso, e non c'è dentro nulla di qualcun altro: si può annullare tutto.
#[tokio::test]
async fn a_commit_that_never_started_can_go_on() {
    let (bench, before) = stopped_before_the_last_commit().await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Last, Main, Topic, Second, First commit");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}

/// Il resto dell'elenco Talea può non capirlo, perché ci sono unioni da rifare, o non averlo, perché git lavora con le
/// patch. Si annulla lo stesso.
#[tokio::test]
async fn a_skip_can_be_undone_whatever_comes_after() {
    for option in ["--rebase-merges", "--apply"] {
        let test = with_conflict();
        test.git(&["switch", "--quiet", "--create", "feature"]);
        test.write("feature.txt", "feature\n");
        test.commit("Feature");
        test.git(&["switch", "--quiet", "main"]);
        test.write("mine.txt", "mine\n");
        test.commit("Mine");
        test.git(&["merge", "--quiet", "--no-edit", "feature"]);
        let bench = Bench::new(test).await;
        let before = bench.picture();
        bench.terminal(&["rebase", "--quiet", option, "topic"]);
        assert_eq!(bench.status().await["paused"]["kind"], "rebase");
        let outcome = bench.call("paused.skip", json!({})).await;
        assert_eq!(outcome, done(false), "{option}");
        assert!(!bench.subjects().contains("Main"), "{option}");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.picture(), before, "{option}");
    }
}

/// La correzione (`fixup!`) di un commit saltato git la unisce a quello di prima. Non è ciò che ci si aspetta: almeno
/// si deve poter annullare.
#[tokio::test]
async fn a_correction_left_without_its_commit_can_be_undone() {
    let test = with_conflict();
    test.write("one.txt", "one\n");
    test.commit("fixup! Main");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.terminal(&["rebase", "--interactive", "--autosquash", "topic"]);
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Topic, Second, First commit");
    assert_eq!(bench.text("one.txt").as_deref(), Some("one\n"));
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}
