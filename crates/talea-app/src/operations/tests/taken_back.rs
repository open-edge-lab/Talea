//! Dal terminale l'utente riprende del lavoro con `git stash pop`, mentre un'operazione lavora o è in pausa. Anche così git
//! scrive `AUTO_MERGE`: quel lavoro non deve sembrare dell'operazione, perché lo stash non c'è più.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::{
    Bench, conflicts, done, merge_topic as merge, rebase_topic as rebase, with_conflict,
    with_two_stories,
};
use super::meanwhile::{WAIT, call_and_act};

const LINES: &str = "a\nb\nc\nd\ne\nf\ng\n";

/// Cambia l'ultima riga di un file, e la mette da parte.
fn put_work_aside(test: &TestRepository, name: &str) {
    let content = String::from_utf8(test.read(name).unwrap()).unwrap();
    test.write(name, &content.replace("h\n", "WORK\n"));
    test.git(&["stash", "push", "--quiet"]);
}

/// Risposta di un comando, se riesce. Con `index` lavora su un altro stage.
fn ask(bench: &Bench, arguments: &[&str], index: Option<&Path>) -> Option<String> {
    let mut git = Command::new("git");
    let git = git.args(arguments).current_dir(bench.test.work_tree());
    let git = git.envs(bench.test.variables());
    let git = git.envs(index.map(|index| ("GIT_INDEX_FILE", index)));
    let output = git.output().unwrap();
    let answer = String::from_utf8(output.stdout).unwrap();
    output.status.success().then(|| answer.trim().to_owned())
}

/// Vero se quella riga si ritrova: nella cartella, in uno stash o nel cestino.
fn is_work_somewhere(bench: &Bench, name: &str) -> bool {
    let is_there = |text: String| text.contains("WORK");
    let trashed = bench.test.parent().join("trash").join(name);
    let mut stashed = (0..bench.stashes()).filter_map(|number| {
        let place = format!("stash@{{{number}}}:{name}");
        ask(bench, &["show", &place], None)
    });
    bench.text(name).is_some_and(is_there)
        || std::fs::read_to_string(trashed).is_ok_and(is_there)
        || stashed.any(is_there)
}

/// `mine.txt` è solo di questo branch, `both.txt` di entrambi. Nessuno dei due c'entra con le operazioni.
fn with_own_files() -> TestRepository {
    let test = TestRepository::with_commit();
    let lines = format!("{LINES}h\n");
    test.write("both.txt", &lines);
    test.commit("Both");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("mine.txt", &lines);
    test.commit("Mine");
    test
}

/// Come avviare un'operazione, e l'hook che la può rifiutare.
fn starting(bench: &Bench, operation: &str) -> (Value, &'static str) {
    let commit = |name| bench.test.git(&["rev-parse", name]);
    let picking = |name| json!({ "commit": commit(name), "localChanges": "keep" });
    match operation {
        "merge.start" => (merge("keep"), "pre-merge-commit"),
        "rebase.start" => (rebase("keep"), "prepare-commit-msg"),
        "commit.revert" => (picking("HEAD"), "prepare-commit-msg"),
        _ => (picking("topic"), "prepare-commit-msg"),
    }
}

/// L'hook dura abbastanza da riprendere il lavoro, poi rifiuta tutto.
async fn refused_while_working(bench: &Bench, operation: &str, is_staged: bool) {
    let (input, hook) = starting(bench, operation);
    bench.user_hook(hook, &format!("{WAIT}; exit 1"));
    let outcome = call_and_act(bench, operation, input, || {
        bench.terminal(&["stash", "pop"]);
        if is_staged {
            bench.terminal(&["add", "--all"]);
        }
    });
    let outcome = outcome.await;
    let is_refused = outcome.as_ref().is_ok_and(|it| it["kind"] == "refused");
    assert!(outcome.is_err() || is_refused, "{operation}: {outcome:?}");
}

#[tokio::test]
async fn work_taken_back_during_a_hook_stays() {
    for operation in ["merge.start", "commit.cherry_pick", "rebase.start"] {
        for is_staged in [false, true] {
            let case = format!("{operation}, staged: {is_staged}");
            // Mentre un rebase lavora, i file di questo branch non ci sono ancora.
            let name = match operation {
                "rebase.start" => "both.txt",
                _ => "mine.txt",
            };
            let test = with_own_files();
            put_work_aside(&test, name);
            let bench = Bench::new(test).await;
            let subjects = bench.subjects();
            refused_while_working(&bench, operation, is_staged).await;
            assert_eq!(bench.subjects(), subjects, "{case}");
            let expected = format!("{LINES}WORK\n");
            assert_eq!(bench.text(name), Some(expected), "{case}");
            // Ciò che ha portato l'operazione se n'è andato.
            let status = bench.test.git(&["status", "--porcelain"]);
            assert_eq!(status, format!(" M {name}"), "{case}");
            assert_eq!(bench.trashed(), "", "{case}");
        }
    }
}

/// Il lavoro ripreso è nello stesso file che cambia l'operazione, e ormai non si possono più separare.
#[tokio::test]
async fn work_joined_with_the_operation_is_not_lost() {
    for operation in ["merge.start", "commit.cherry_pick", "rebase.start"] {
        for is_staged in [false, true] {
            let test = with_two_stories();
            put_work_aside(&test, "shared.txt");
            let bench = Bench::new(test).await;
            let subjects = bench.subjects();
            refused_while_working(&bench, operation, is_staged).await;
            assert_eq!(bench.subjects(), subjects, "{operation}");
            let is_found = is_work_somewhere(&bench, "shared.txt");
            assert!(is_found, "{operation}, staged: {is_staged}");
            assert_eq!(bench.text("topic.txt"), None, "{operation}");
        }
    }
}

/// Un altro client crea un commit con un file solo, spostando il branch senza passare da `git commit`.
fn commit_from_another_client(bench: &Bench, name: &str, content: &str) {
    bench.test.write(name, content);
    let index = bench.test.work_tree().join(".git/their-index");
    let git = |arguments: &[&str]| ask(bench, arguments, Some(&index)).unwrap();
    git(&["read-tree", "HEAD"]);
    git(&["add", name]);
    let tree = git(&["write-tree"]);
    let commit = git(&["commit-tree", "-p", "HEAD", "-m", "Theirs", &tree]);
    git(&["update-ref", "-m", "commit: Theirs", "HEAD", &commit]);
    bench.test.git(&["add", name]);
}

/// Il lavoro era tornato già prima, e git se ne ricorda ancora. Non è in stage, e nessun commit lo contiene.
#[tokio::test]
async fn work_taken_back_before_a_merge_stays() {
    let test = with_own_files();
    put_work_aside(&test, "mine.txt");
    test.git(&["stash", "pop", "--quiet"]);
    let bench = Bench::new(test).await;
    bench.user_hook("pre-merge-commit", WAIT);
    let outcome = call_and_act(&bench, "merge.start", merge("keep"), || {
        commit_from_another_client(&bench, "README.md", "fixed\n");
    });
    outcome.await.unwrap_err();
    assert!(bench.subjects().starts_with("Theirs, Mine, "));
    let expected = format!("{LINES}WORK\n");
    assert_eq!(bench.text("mine.txt"), Some(expected));
    let status = bench.test.git(&["status", "--porcelain"]);
    assert_eq!(status, " M mine.txt");
}

/// Risolti i conflitti si può riprendere uno stash, anche prima di aver concluso. Poi si cambia idea.
#[tokio::test]
async fn work_taken_back_during_a_pause_stays() {
    // `lines.txt` lo cambia anche l'operazione, senza conflitti.
    for name in ["mine.txt", "lines.txt"] {
        for operation in ["merge.start", "commit.cherry_pick", "rebase.start"] {
            let case = format!("{operation}, {name}");
            let test = with_conflict();
            let lines = format!("{LINES}h\n");
            test.write("mine.txt", &lines);
            test.write("lines.txt", &lines);
            test.commit("Mine");
            test.git(&["switch", "--quiet", "topic"]);
            test.write("lines.txt", &lines.replace('a', "TOPIC"));
            test.git(&["add", "lines.txt"]);
            test.git(&["commit", "--quiet", "--amend", "--no-edit"]);
            test.git(&["switch", "--quiet", "main"]);
            // Le due versioni di `lines.txt` hanno una storia in comune.
            put_work_aside(&test, name);
            let bench = Bench::new(test).await;
            let subjects = bench.subjects();
            let (input, _) = starting(&bench, operation);
            assert_eq!(bench.call(operation, input).await, conflicts(), "{case}");
            for conflicted in ["shared.txt", "lines.txt"] {
                bench.test.write(conflicted, &lines);
                bench.terminal(&["add", conflicted]);
            }
            bench.terminal(&["stash", "pop"]);
            bench.terminal(&["add", "--all"]);
            bench.call("paused.abort", json!({})).await;
            assert_eq!(bench.status().await["paused"], Value::Null, "{case}");
            assert_eq!(bench.subjects(), subjects, "{case}");
            assert!(is_work_somewhere(&bench, name), "{case}");
        }
    }
}

/// Un rebase dal terminale si ferma fra un commit e l'altro, perché le prove non passano: non sta applicando nulla, e tutto
/// ciò che è in stage è dell'utente.
#[tokio::test]
async fn work_taken_back_between_two_commits_stays() {
    let test = with_own_files();
    put_work_aside(&test, "both.txt");
    let bench = Bench::new(test).await;
    let subjects = bench.subjects();
    bench.terminal(&["rebase", "--exec", "exit 1", "topic"]);
    assert_eq!(bench.status().await["paused"]["kind"], "rebase");
    bench.terminal(&["stash", "pop"]);
    bench.terminal(&["add", "--all"]);
    bench.call("paused.abort", json!({})).await;
    assert_eq!(bench.status().await["paused"], Value::Null);
    assert_eq!(bench.subjects(), subjects);
    assert!(is_work_somewhere(&bench, "both.txt"));
}

/// Talea ha messo da parte le modifiche, e mentre lavora un hook l'utente non le vede più: le cerca, le riprende e continua a
/// scrivere. Alla fine non c'è nulla da rimettere a posto, e nemmeno da cercare in uno stash.
#[tokio::test]
async fn work_put_aside_by_talea_can_be_taken_back_by_hand() {
    for code in [0, 1] {
        let test = with_own_files();
        for name in ["both.txt", "mine.txt"] {
            test.write(name, &format!("{LINES}WORK\n"));
        }
        let bench = Bench::new(test).await;
        bench.user_hook("pre-merge-commit", &format!("{WAIT}; exit {code}"));
        let input = merge("put_aside");
        let outcome = call_and_act(&bench, "merge.start", input, || {
            bench.terminal(&["stash", "pop"]);
            bench
                .test
                .write("mine.txt", &format!("{LINES}WORK\nMORE\n"));
        });
        let outcome = outcome.await.unwrap();
        if code == 0 {
            assert_eq!(outcome, done(false));
        } else {
            assert_eq!(outcome["kind"], "refused");
        }
        let expected = [
            ("both.txt", format!("{LINES}WORK\n")),
            ("mine.txt", format!("{LINES}WORK\nMORE\n")),
        ];
        for (name, content) in expected {
            assert_eq!(bench.text(name), Some(content), "{code}");
        }
        assert_eq!(bench.stashes(), 0, "{code}");
        assert_eq!(
            bench.call("waiting.read", json!({})).await,
            Value::Null,
            "{code}"
        );
    }
}
