//! Storie rovinate: orologi sbagliati, cicli, commit che mancano.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::{Opened, commit, repository_with_a_merge, subjects};

/// Un commit fatto con l'orologio indietro di anni resta comunque sopra il suo genitore.
#[tokio::test]
async fn wrong_clocks_do_not_turn_history_upside_down() {
    let test = TestRepository::unborn();
    commit(&test, "Parent", 1_000_000);
    commit(&test, "Child", 1_000);
    test.git(&["checkout", "--quiet", "-b", "other", "HEAD~"]);
    commit(&test, "Other", 1_000_100);

    let subjects = Opened::new(&test).await.subjects(json!({})).await;

    assert_eq!(subjects, ["Other", "Child", "Parent"]);
}

/// Un innesto può rendere un commit antenato di sé stesso. Chi segue i genitori senza accorgersene
/// non finisce mai, e blocca anche gli altri repository.
#[tokio::test]
async fn commits_that_descend_from_themselves_are_all_shown() {
    let test = repository_with_a_merge();
    let root = test.git(&["rev-list", "--max-parents=0", "main"]);
    let head = test.git(&["rev-parse", "main"]);
    test.write(".git/info/grafts", &format!("{root} {head}\n"));

    let opened = Opened::new(&test).await;

    let mut subjects = opened.subjects(json!({})).await;
    subjects.sort();
    assert_eq!(
        subjects,
        ["Join", "Latest", "Main work", "Side work", "Start"]
    );
    let isolated = json!({ "isolated": "refs/heads/side" });
    assert_eq!(opened.subjects(isolated).await.len(), 5);
}

#[tokio::test]
async fn failed_reading_is_repeated_only_when_asked() {
    let test = repository_with_a_merge();
    let root = test.git(&["rev-list", "--max-parents=0", "main"]);
    let object = test
        .work_tree()
        .join(".git/objects")
        .join(&root[..2])
        .join(&root[2..]);
    let aside = test.parent().join("aside");
    std::fs::rename(&object, &aside).unwrap();
    let opened = Opened::new(&test).await;
    let rows = async || {
        let input = json!({ "repository": opened.id, "from": 0, "count": 100 });
        let answer = opened.app.call("history.rows", input).await;
        answer.map_err(|error| error.code)
    };

    assert_eq!(rows().await.unwrap_err(), ErrorCode::GitCommandFailed);
    std::fs::rename(&aside, &object).unwrap();
    assert_eq!(rows().await.unwrap_err(), ErrorCode::GitCommandFailed);
    opened.call("refs.list", json!({})).await;
    assert_eq!(subjects(&rows().await.unwrap()).len(), 5);
}
