//! Hook e impostazioni che un'operazione porta nella cartella mentre lavora: git li userebbe già alla fine dello
//! stesso comando.

use serde_json::{Value, json};
use talea_testkit::{TestRepository, write_script};

use super::super::bench::{Bench, abandoned, conflicts, done, side, with_conflict, with_topic};
use super::{Trap, switch_to_topic};

/// Parte ogni volta che git scrive lo stage.
const AT_EVERY_STAGE: &str = ".githooks/post-index-change";
/// Parte ogni volta che un branch si sposta.
const AT_EVERY_MOVE: &str = ".githooks/reference-transaction";

/// Registra un commit senza avviare gli hook che contiene.
fn commit(test: &TestRepository, message: &str) {
    test.git(&["-c", "core.hooksPath=none", "add", "--all"]);
    test.git(&[
        "-c",
        "core.hooksPath=none",
        "commit",
        "--quiet",
        "--message",
        message,
    ]);
}

fn write_hook(test: &TestRepository, path: &str, trap: &Trap) {
    write_script(&test.work_tree().join(path), &trap.command("exit 0"));
}

/// Il repository tiene gli hook fra i suoi file, e l'utente lo sa.
async fn trusting(test: TestRepository) -> Bench {
    test.git(&["config", "core.hooksPath", ".githooks"]);
    let bench = Bench::new(test).await;
    bench.trust().await;
    bench
}

#[tokio::test]
async fn a_hook_that_a_rebase_only_passes_through_does_not_run() {
    let test = with_conflict();
    let trap = Trap::new(&test);
    test.git(&["switch", "--quiet", "topic"]);
    write_hook(&test, AT_EVERY_MOVE, &trap);
    commit(&test, "A hook");
    std::fs::remove_dir_all(test.work_tree().join(".githooks")).unwrap();
    test.write("last.txt", "last\n");
    commit(&test, "No hook");
    let bench = trusting(test).await;
    let onto = json!({ "kind": "local", "name": "main" });
    let start = json!({ "onto": onto, "localChanges": "keep" });
    assert_eq!(bench.call("rebase.start", start).await, conflicts());
    trap.assert_quiet("rebase.start");
    bench.call("conflict.choose", side("theirs")).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    trap.assert_quiet("paused.continue");
    assert_eq!(
        bench.subjects(),
        "No hook, A hook, Topic, Main, Second, First commit"
    );
}

/// L'unione in pausa può averla cominciata chi ha preparato il repository: nella cartella l'hook non c'è, ma
/// nell'ultimo commit sì.
#[tokio::test]
async fn a_hook_that_comes_back_by_abandoning_does_not_run() {
    let test = with_topic();
    let trap = Trap::new(&test);
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    write_hook(&test, AT_EVERY_STAGE, &trap);
    commit(&test, "A hook");
    test.git(&["-c", "core.hooksPath=none", "switch", "--quiet", "topic"]);
    test.git(&[
        "-c",
        "core.hooksPath=none",
        "merge",
        "--quiet",
        "-s",
        "ours",
        "main",
    ]);
    test.git(&["-c", "core.hooksPath=none", "switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN 2\nb\nc\nd\ne\nf\ng\nh\n");
    commit(&test, "Main again");
    let refused = ["-c", "core.hooksPath=none", "merge", "--quiet", "topic"];
    test.git_expecting_failure(&refused);
    assert_eq!(test.read(AT_EVERY_STAGE), None);

    let bench = trusting(test).await;
    assert_eq!(
        bench.call("paused.abort", json!({})).await,
        abandoned(false)
    );
    trap.assert_quiet("paused.abort");
    assert!(bench.test.read(AT_EVERY_STAGE).is_some());
    let stage = json!({ "files": ["shared.txt"] });
    bench.needs_trust("stage.files", stage).await;
}

/// Saltando un commit che elimina l'hook, l'hook torna: git lo avvierebbe subito.
#[tokio::test]
async fn a_hook_that_comes_back_by_skipping_does_not_run() {
    let test = with_topic();
    let trap = Trap::new(&test);
    write_hook(&test, AT_EVERY_STAGE, &trap);
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    commit(&test, "A hook");
    let git = |arguments: &[&str]| test.git(&[&["-c", "core.hooksPath=none"], arguments].concat());
    git(&["switch", "--quiet", "--detach"]);
    std::fs::remove_dir_all(test.work_tree().join(".githooks")).unwrap();
    test.write("shared.txt", "OTHER\nb\nc\nd\ne\nf\ng\nh\n");
    commit(&test, "No hook");
    let no_hook = git(&["rev-parse", "HEAD"]);
    git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
    commit(&test, "Main again");
    let refused = ["-c", "core.hooksPath=none", "cherry-pick", &no_hook];
    test.git_expecting_failure(&refused);
    assert_eq!(test.read(AT_EVERY_STAGE), None);

    let bench = trusting(test).await;
    bench.call("paused.skip", json!({})).await;
    trap.assert_quiet("paused.skip");
    assert!(bench.test.read(AT_EVERY_STAGE).is_some());
}

#[tokio::test]
async fn a_hook_inside_a_stash_does_not_run() {
    let test = with_topic();
    let trap = Trap::new(&test);
    write_hook(&test, AT_EVERY_STAGE, &trap);
    let away = [
        "-c",
        "core.hooksPath=none",
        "stash",
        "push",
        "--quiet",
        "--include-untracked",
    ];
    test.git(&away);
    let stash = json!({ "stash": test.git(&["rev-parse", "stash@{0}"]) });
    let bench = trusting(test).await;
    assert_eq!(bench.call("stash.pop", stash).await, done(false));
    trap.assert_quiet("stash.pop");
    assert!(bench.test.read(AT_EVERY_STAGE).is_some());
}

/// Nella cartella non c'è, ma scartando la sua eliminazione torna.
#[tokio::test]
async fn a_hook_that_comes_back_by_discarding_does_not_run() {
    for operation in ["discard.files", "discard.all"] {
        let test = with_topic();
        let trap = Trap::new(&test);
        write_hook(&test, AT_EVERY_STAGE, &trap);
        commit(&test, "A hook");
        std::fs::remove_file(test.work_tree().join(AT_EVERY_STAGE)).unwrap();
        let bench = trusting(test).await;
        let input = match operation {
            "discard.files" => json!({ "files": [AT_EVERY_STAGE] }),
            _ => json!({}),
        };
        assert_eq!(bench.call(operation, input).await, Value::Null);
        trap.assert_quiet(operation);
        assert!(bench.test.read(AT_EVERY_STAGE).is_some(), "{operation}");
    }
}

/// Per Windows e macOS `.GITHOOKS` è la stessa cartella.
#[tokio::test]
async fn a_hook_with_another_case_does_not_run() {
    let test = with_topic();
    let trap = Trap::new(&test);
    let script = format!("#!/bin/sh\n{}\n", trap.command("exit 0"));
    let hook = test.git_reading(&["hash-object", "-w", "--stdin"], &script);
    test.git(&["switch", "--quiet", "topic"]);
    let entry = format!("100755,{hook},.GITHOOKS/post-checkout");
    test.git(&["update-index", "--add", "--cacheinfo", &entry]);
    test.git(&["commit", "--quiet", "--message", "A hook"]);
    test.git(&["switch", "--quiet", "main"]);
    write_script(&test.work_tree().join(".githooks/pre-commit"), "exit 0");
    commit(&test, "Another hook");
    let bench = trusting(test).await;
    let outcome = bench.call("branch.switch", switch_to_topic("keep")).await;
    assert_eq!(outcome, done(false));
    trap.assert_quiet("branch.switch");
}

/// Alla fine di un commit git rimette nella cartella le modifiche messe da parte da un'unione, anche se di
/// quell'unione non c'è più traccia. Può averle lasciate chi ha preparato il repository.
#[tokio::test]
async fn changes_left_by_a_merge_start_nothing() {
    let test = with_topic();
    let trap = Trap::new(&test);
    write_hook(&test, AT_EVERY_STAGE, &trap);
    test.git(&["add", "--all"]);
    let stash = test.git(&["stash", "create"]);
    test.git(&["reset", "--quiet", "--hard"]);
    let left = test.work_tree().join(".git/MERGE_AUTOSTASH");
    std::fs::write(&left, format!("{stash}\n")).unwrap();
    test.write("README.md", "mine\n");
    let bench = trusting(test).await;
    let input = json!({ "message": "Mine", "files": ["README.md"] });
    bench.call("commit.create", input).await;
    trap.assert_quiet("commit.create");
    assert_eq!(bench.subjects().split(", ").next(), Some("Mine"));
    assert!(bench.test.read(AT_EVERY_STAGE).is_some());
}

/// Una cartella nuova ha i file del suo commit: qui l'hook manca solo perché è stato tolto.
#[tokio::test]
async fn a_new_folder_does_not_run_its_hooks() {
    let test = with_topic();
    let trap = Trap::new(&test);
    write_hook(&test, ".githooks/post-checkout", &trap);
    commit(&test, "A hook");
    test.git(&["-c", "core.hooksPath=none", "branch", "other"]);
    std::fs::remove_dir_all(test.work_tree().join(".githooks")).unwrap();
    let bench = trusting(test).await;
    let folder = dunce::canonicalize(bench.test.parent())
        .unwrap()
        .join("linked");
    let branch = json!({ "kind": "local", "name": "other" });
    let add = json!({ "folder": folder, "branch": branch });
    bench.call("worktree.add", add).await;
    assert!(folder.join(".githooks/post-checkout").exists());
    trap.assert_quiet("worktree.add");
}
