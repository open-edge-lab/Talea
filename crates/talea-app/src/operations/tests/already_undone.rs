//! Passi che qualcuno ha già annullato da sé: non impediscono di annullare quelli prima.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::{Bench, with_topic};
use super::trust::switch_to_topic;

/// Un commit, poi un'altra modifica: annullandole tutte e due si torna a prima del commit.
async fn after_a_commit(
    test: TestRepository,
    operation: &str,
    input: impl FnOnce(&TestRepository) -> Value,
    undo_by_hand: impl FnOnce(&Bench),
) {
    let bench = Bench::new(test).await;
    let before = bench.test.git(&["rev-parse", "HEAD"]);
    bench.test.write("mine.txt", "mine\n");
    let commit = json!({ "message": "Mine", "files": ["mine.txt"] });
    bench.call("commit.create", commit).await;
    let input = input(&bench.test);
    bench.call(operation, input).await;
    undo_by_hand(&bench);
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.next_undo().await, "commit", "{operation}");
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.test.git(&["rev-parse", "HEAD"]), before);
    assert_eq!(bench.next_undo().await, Value::Null);
}

fn head(test: &TestRepository) -> String {
    test.git(&["rev-parse", "HEAD"])
}

#[tokio::test]
async fn a_new_branch_deleted_in_the_terminal() {
    let input = |test: &TestRepository| json!({ "name": "fresh", "start": head(test) });
    after_a_commit(with_topic(), "branch.create", input, |bench| {
        bench.terminal(&["branch", "--delete", "--force", "fresh"]);
    })
    .await;
}

#[tokio::test]
async fn a_deleted_branch_created_again() {
    let input = |_: &TestRepository| json!({ "name": "topic" });
    let topic = with_topic();
    let commit = topic.git(&["rev-parse", "topic"]);
    after_a_commit(topic, "branch.delete_unmerged", input, |bench| {
        bench.terminal(&["branch", "topic", &commit]);
    })
    .await;
}

#[tokio::test]
async fn a_new_name_taken_back() {
    let input = |_: &TestRepository| json!({ "name": "topic", "newName": "other" });
    after_a_commit(with_topic(), "branch.rename", input, |bench| {
        bench.terminal(&["branch", "--move", "other", "topic"]);
    })
    .await;
}

#[tokio::test]
async fn a_new_tag_deleted_in_the_terminal() {
    let input = |test: &TestRepository| json!({ "name": "v1", "commit": head(test) });
    after_a_commit(with_topic(), "tag.create", input, |bench| {
        bench.terminal(&["tag", "--delete", "v1"]);
    })
    .await;
}

#[tokio::test]
async fn a_switch_made_back_in_the_terminal() {
    let input = |_: &TestRepository| switch_to_topic("keep");
    after_a_commit(with_topic(), "branch.switch", input, |bench| {
        bench.terminal(&["switch", "main"]);
    })
    .await;
}

/// Con un file ignorato Annulla non elimina la cartella: lo fa l'utente, che ha visto che cosa contiene.
#[tokio::test]
async fn a_linked_folder_deleted_by_hand() {
    let test = with_topic();
    let folder = dunce::canonicalize(test.parent()).unwrap();
    let folder = folder.join("another folder");
    for is_forgotten in [false, true] {
        let place = folder.clone();
        let input = move |_: &TestRepository| {
            let branch = json!({ "kind": "local", "name": "topic" });
            json!({ "folder": place, "branch": branch })
        };
        let test = with_topic();
        after_a_commit(test, "worktree.add", input, |bench| {
            std::fs::remove_dir_all(&folder).unwrap();
            if is_forgotten {
                bench.terminal(&["worktree", "prune"]);
            }
        })
        .await;
    }
}

/// Un commit tolto con `git reset`: non c'è più nulla da annullare, e lo stage resta com'è.
#[tokio::test]
async fn a_commit_taken_back_in_the_terminal() {
    let bench = Bench::new(with_topic()).await;
    bench.test.write("mine.txt", "mine\n");
    let commit = json!({ "message": "Mine", "files": ["mine.txt"] });
    bench.call("commit.create", commit).await;
    bench.terminal(&["reset", "--soft", "HEAD~1"]);
    let before = bench.picture();
    let undone = bench.call("undo.last", json!({})).await;
    // Il messaggio serve ancora a chi vuole riprovare.
    assert_eq!(undone["message"], "Mine");
    assert_eq!(bench.picture(), before);
}
