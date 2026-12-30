//! Lavoro fatto durante una pausa: abbandonando l'operazione resta, anche nei file che aveva portato lei.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::{
    Bench, abandoned, blocked, conflicts, merge_topic as merge, rebase_topic as rebase,
    with_conflict, with_topic,
};
use super::waiting::stashed;

const WORK: &str = "first\nfrom topic\nan hour of work\n";

/// Come `with_conflict`, ma `topic` cambia anche `README.md`, che si unisce senza conflitti.
pub fn with_a_clean_file() -> TestRepository {
    let test = with_conflict();
    test.git(&["switch", "--quiet", "topic"]);
    test.write("README.md", "first\nfrom topic\n");
    test.git(&["commit", "--quiet", "--all", "--amend", "--no-edit"]);
    test.git(&["switch", "--quiet", "main"]);
    test
}

fn staged(bench: &Bench, name: &str) -> String {
    bench.test.git(&["show", &format!(":{name}")])
}

/// Di un file che l'unione non ha toccato l'utente ha due versioni: quella pronta, e quella a cui lavora ancora.
#[tokio::test]
async fn both_versions_of_an_own_file_stay() {
    let bench = Bench::new(with_conflict()).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    bench.test.write("README.md", "ready\n");
    let files = json!({ "files": ["README.md"] });
    bench.call("stage.files", files).await;
    bench.test.write("README.md", "still working\n");
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    assert_eq!(staged(&bench, "README.md"), "ready");
    assert_eq!(bench.text("README.md").as_deref(), Some("still working\n"));
}

/// Durante la pausa l'utente rende eseguibile un file che non c'entra: il contenuto è lo stesso, i permessi no.
#[tokio::test]
async fn staged_permissions_stay() {
    let bench = Bench::new(with_conflict()).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    bench.terminal(&["update-index", "--chmod=+x", "README.md"]);
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned(false));
    let staged = bench.test.git(&["ls-files", "--stage", "README.md"]);
    assert!(staged.starts_with("100755"), "{staged}");
}

/// Un rebase riscrive tutto: le due versioni passano da uno stash.
#[tokio::test]
async fn both_versions_stay_after_a_rebase() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.test.write("README.md", "ready\n");
    let files = json!({ "files": ["README.md"] });
    bench.call("stage.files", files).await;
    bench.test.write("README.md", "still working\n");
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    assert_eq!(staged(&bench, "README.md"), "ready");
    assert_eq!(bench.text("README.md").as_deref(), Some("still working\n"));
    assert_eq!(bench.stashes(), 0);
}

/// Saltando un commit la versione pronta non può restare in stage: finirebbe nel commit successivo.
#[tokio::test]
async fn a_commit_is_not_skipped_over_two_versions() {
    let test = with_conflict();
    let copy = json!({ "commit": test.git(&["rev-parse", "topic"]), "localChanges": "keep" });
    let bench = Bench::new(test).await;
    bench.call("commit.cherry_pick", copy).await;
    bench.test.write("README.md", "ready\n");
    let files = json!({ "files": ["README.md"] });
    bench.call("stage.files", files).await;
    bench.test.write("README.md", "still working\n");
    let before = bench.picture();
    let outcome = bench.call("paused.skip", json!({})).await;
    assert_eq!(outcome, blocked(&["README.md"]));
    assert_eq!(bench.picture(), before);
}

/// L'utente corregge un file che si era già unito da sé, e lo mette in stage oppure no.
async fn work_on_a_merged_file(is_staged: bool) -> Bench {
    let bench = Bench::new(with_a_clean_file()).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    assert_eq!(staged(&bench, "README.md"), "first\nfrom topic");
    bench.test.write("README.md", WORK);
    if is_staged {
        let files = json!({ "files": ["README.md"] });
        bench.call("stage.files", files).await;
    }
    bench
}

#[tokio::test]
async fn work_on_a_file_already_merged_stays() {
    for is_staged in [false, true] {
        let bench = work_on_a_merged_file(is_staged).await;
        assert_eq!(
            bench.call("paused.abort", json!({})).await,
            abandoned(false)
        );
        assert_eq!(bench.text("README.md").as_deref(), Some(WORK));
        // In stage torna solo ciò che ci ha messo l'utente.
        let expected = if is_staged { WORK.trim() } else { "first" };
        assert_eq!(staged(&bench, "README.md"), expected);
        assert_eq!(bench.text("topic.txt"), None);
    }
}

/// Anche in un file nuovo, che il branch corrente non ha.
#[tokio::test]
async fn work_on_a_file_brought_by_the_merge_stays() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge("keep")).await;
    bench.test.write("topic.txt", "topic\nan hour of work\n");
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    let work = bench.text("topic.txt");
    assert_eq!(work.as_deref(), Some("topic\nan hour of work\n"));
    let status = bench.status().await;
    assert_eq!(status["untracked"], json!(["topic.txt"]));
    assert_eq!(status["staged"], json!([]));
}

/// Con un rebase il file torna alla versione del branch, che ha già ciò che il commit aveva cambiato: le due non si
/// uniscono da sole, e il lavoro resta in uno stash.
#[tokio::test]
async fn work_on_a_file_already_rebased_is_in_a_stash() {
    let test = with_conflict();
    test.write("README.md", "first\nfrom main\n");
    test.git(&["commit", "--quiet", "--all", "--amend", "--no-edit"]);
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("keep")).await;
    let work = "first\nfrom main\nan hour of work\n";
    bench.test.write("README.md", work);
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, abandoned(true));
    let readme = bench.text("README.md");
    assert_eq!(readme.as_deref(), Some("first\nfrom main\n"));
    assert_eq!(stashed(&bench, "README.md"), work.trim());
    assert_eq!(bench.stashes(), 1);
}

/// Rebase fermo dopo il primo commit, perché un controllo non riesce. L'utente corregge e crea un commit.
async fn with_an_own_commit() -> Bench {
    let test = with_topic();
    test.write("main.txt", "wrong\n");
    test.commit("One");
    test.write("two.txt", "two\n");
    test.commit("Two");
    let script = "#!/bin/sh\ngrep -q right main.txt\n";
    std::fs::write(test.parent().join("check.sh"), script).unwrap();
    let bench = Bench::new(test).await;
    bench.terminal(&["rebase", "--exec", "sh ../check.sh", "topic"]);
    bench.trust().await;
    bench.test.write("main.txt", "right\n");
    bench.test.write("notes.txt", "an hour of work\n");
    let files = json!(["main.txt", "notes.txt"]);
    let input = json!({ "message": "Mine", "files": files });
    bench.call("commit.create", input).await;
    bench
}

fn with_stray_commits(count: u64) -> Value {
    let mut outcome = abandoned(false);
    outcome["strayCommits"] = json!(count);
    outcome
}

/// Il suo commit non è in nessun branch: lo si dice, e Annulla ci torna.
#[tokio::test]
async fn an_own_commit_is_mentioned_and_can_be_reached() {
    let bench = with_an_own_commit().await;
    let last = bench.test.git(&["rev-parse", "HEAD"]);
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, with_stray_commits(1));
    assert_eq!(bench.subjects(), "Two, One, Second, First commit");
    assert_eq!(bench.text("notes.txt"), None);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.test.git(&["rev-parse", "HEAD"]), last);
    let notes = bench.text("notes.txt");
    assert_eq!(notes.as_deref(), Some("an hour of work\n"));
}

/// Un commit unito alla sua correzione (`fixup!`) è una copia di tutti e due: non lo ha creato l'utente.
#[tokio::test]
async fn a_joined_correction_is_not_an_own_commit() {
    let test = with_topic();
    for (name, message) in [("one.txt", "One"), ("two.txt", "fixup! One")] {
        test.write(name, "new\n");
        test.commit(message);
    }
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Main");
    let bench = Bench::new(test).await;
    bench.terminal(&["rebase", "--interactive", "--autosquash", "topic"]);
    assert_eq!(bench.subjects(), "One, Topic, Second, First commit");
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
}

/// Un file aperto altrove, rimasto com'era, non toglie nulla al resto della risposta.
#[cfg(windows)]
#[tokio::test]
async fn a_file_in_use_does_not_hide_an_own_commit() {
    let bench = with_an_own_commit().await;
    let held = bench.hold("shared.txt");
    let outcome = bench.call("paused.abort", json!({})).await;
    drop(held);
    assert_eq!(outcome["strayCommits"], 1, "{outcome}");
    assert_eq!(outcome["filesLeftBehind"], json!(["shared.txt"]));
}

/// Gli elenchi di un rebase può averli scritti chi ha preparato il repository: uno falso non fa sparire il commit in
/// silenzio.
#[tokio::test]
async fn a_false_list_does_not_hide_an_own_commit() {
    let unknown = format!("{}\n", "12".repeat(20));
    let too_long = "\n".repeat(17 * 1024 * 1024);
    for (list, content, expected) in [
        ("rewritten-pending", unknown, 1),
        // Nel dubbio si conta anche quello copiato da git.
        ("rewritten-list", too_long, 2),
    ] {
        let bench = with_an_own_commit().await;
        let last = bench.test.git(&["rev-parse", "HEAD"]);
        let folder = bench.test.work_tree().join(".git/rebase-merge");
        std::fs::write(folder.join(list), content).unwrap();
        let outcome = bench.call("paused.abort", json!({})).await;
        assert_eq!(outcome, with_stray_commits(expected), "{list}");
        bench.call("undo.last", json!({})).await;
        assert_eq!(bench.test.git(&["rev-parse", "HEAD"]), last, "{list}");
    }
}

/// Se un branch lo contiene non è perso, e non c'è nulla da dire.
#[tokio::test]
async fn an_own_commit_with_a_branch_is_not_mentioned() {
    let bench = with_an_own_commit().await;
    bench.terminal(&["branch", "kept"]);
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, with_stray_commits(0));
}

/// I commit che il rebase ha già copiato, anche con un conflitto risolto, non sono lavoro nuovo.
#[tokio::test]
async fn copies_are_not_mentioned() {
    let test = with_conflict();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nAGAIN\n");
    test.commit("Again");
    test.write("topic.txt", "from main\n");
    test.commit("Clashing");
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("keep")).await;
    let choice = json!({ "path": "shared.txt", "side": "theirs" });
    bench.call("conflict.choose", choice).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, conflicts());
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
}

/// Ciò che non si riesce a riportare sopra al branch resta in uno stash, e lo si dice.
#[tokio::test]
async fn work_that_does_not_fit_stays_in_a_stash() {
    let test = with_conflict();
    test.write("later.txt", "from the commit\n");
    test.commit("Later");
    let bench = Bench::new(test).await;
    bench.call("rebase.start", rebase("keep")).await;
    bench.test.write("later.txt", "an hour of work\n");
    let files = json!({ "files": ["later.txt"] });
    bench.call("stage.files", files).await;
    assert_eq!(bench.call("paused.abort", json!({})).await, abandoned(true));
    let later = bench.text("later.txt");
    assert_eq!(later.as_deref(), Some("from the commit\n"));
    assert_eq!(stashed(&bench, "later.txt"), "an hour of work");
}
