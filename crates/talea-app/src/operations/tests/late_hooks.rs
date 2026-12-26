//! Hook che falliscono quando git ha già finito.

use serde_json::json;
use talea_core::ErrorCode;

use super::bench::{Bench, done, merge_topic as merge, with_topic, with_two_stories};
use super::trust::switch_to_topic;

/// Quando parte `post-checkout` la cartella è già completa: git risponde con un errore, ma la tiene.
#[tokio::test]
async fn a_linked_folder_is_complete() {
    let bench = Bench::new(with_topic()).await;
    let folder = dunce::canonicalize(bench.test.parent())
        .unwrap()
        .join("topic folder");
    bench.user_hook("post-checkout", "echo offline >&2; exit 1");
    let add = json!({ "folder": folder, "branch": { "kind": "local", "name": "topic" } });
    bench.call("worktree.add", add.clone()).await;
    assert!(folder.join("topic.txt").exists());
    let again = bench.try_call("worktree.add", add).await;
    assert_eq!(again, Err(ErrorCode::FolderNotEmpty));
}

/// Lo stesso hook, dal terminale, non impedisce di cambiare branch.
#[tokio::test]
async fn the_branch_changes_anyway() {
    let bench = Bench::new(with_topic()).await;
    bench.user_hook("post-checkout", "echo offline >&2; exit 1");
    let outcome = bench.call("branch.switch", switch_to_topic("keep")).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.test.git(&["branch", "--show-current"]), "topic");
}

/// L'operazione riesce, ma subito dopo un antivirus tiene occupato un hook appena arrivato: Talea non
/// riesce a rileggere i programmi.
#[cfg(windows)]
#[tokio::test]
async fn two_branches_are_not_mixed() {
    use std::os::windows::fs::OpenOptionsExt;

    use talea_testkit::TestRepository;

    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nh\n");
    test.write(".hooks/pre-commit", "#!/bin/sh\nexit 0\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\nc\nd\ne\nf\ng\nh\n");
    test.write(".hooks/pre-commit", "#!/bin/sh\n# topic\nexit 0\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["config", "core.hooksPath", ".hooks"]);
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let hook = test.work_tree().join(".hooks/pre-commit");
    let bench = Bench::new(test).await;
    bench.trust().await;
    let scanning = std::thread::spawn(move || {
        loop {
            let mut options = std::fs::File::options();
            let options = options.read(true).share_mode(0);
            let is_new = std::fs::read_to_string(&hook).is_ok_and(|text| text.contains("topic"));
            if is_new && let Ok(file) = options.open(&hook) {
                std::thread::sleep(std::time::Duration::from_secs(3));
                drop(file);
                return;
            }
            std::thread::yield_now();
        }
    });
    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    scanning.join().unwrap();
    // I programmi di `topic` non si conoscono ancora: le modifiche restano nello stash.
    assert_eq!(outcome, done(true));
    assert_eq!(bench.test.git(&["branch", "--show-current"]), "topic");
    assert!(bench.text("shared.txt").unwrap().starts_with("TOPIC"));
}

/// Il branch cambia, ma subito dopo un altro programma prenota lo stage: le modifiche non possono tornare, e non
/// vanno rimesse come se si fosse ancora sul branch di prima.
#[tokio::test]
async fn work_that_cannot_come_back_does_not_mix_two_branches() {
    let test = with_topic();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    // Il terzo argomento dice se è cambiato il branch, e non solo dei file.
    let script = "[ \"$3\" = 0 ] && exit 0; touch .git/index.lock; exit 1";
    bench.user_hook("post-checkout", script);
    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    assert_eq!(outcome, done(true));
    std::fs::remove_file(bench.test.work_tree().join(".git/index.lock")).unwrap();
    assert_eq!(bench.test.git(&["branch", "--show-current"]), "topic");
    assert!(bench.text("shared.txt").unwrap().starts_with("TOPIC"));
    assert_eq!(bench.stashes(), 1);
}

/// Lo stesso da un branch senza commit.
#[tokio::test]
async fn a_new_history_is_left_anyway() {
    let test = with_topic();
    test.git(&["switch", "--quiet", "--orphan", "fresh"]);
    let bench = Bench::new(test).await;
    bench.user_hook("post-checkout", "exit 1");
    let outcome = bench.call("branch.switch", switch_to_topic("keep")).await;
    assert_eq!(outcome, done(false));
    assert_eq!(bench.subjects(), "Topic, Second, First commit");
}

/// Anche dopo aver rimesso dei file git avvia `post-checkout`.
#[tokio::test]
async fn files_are_discarded_anyway() {
    let test = with_topic();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    bench.user_hook("post-checkout", "echo offline >&2; exit 1");
    let input = json!({ "files": ["README.md"] });
    bench.there_and_back("discard.files", input).await;
}

/// Un hook può scrivere le stesse parole con cui git dice di non essere riuscito.
#[tokio::test]
async fn words_of_a_hook_do_not_stop_an_undo() {
    let test = with_two_stories();
    test.write("README.md", "mine\n");
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nMINE\n");
    let bench = Bench::new(test).await;
    let before = bench.picture();
    bench.call("merge.start", merge("put_aside")).await;
    let script = "echo 'cache: unable to create file /tmp/x' >&2; exit 0";
    bench.user_hook("post-checkout", script);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.picture(), before);
}
