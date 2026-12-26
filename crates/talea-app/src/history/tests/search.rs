//! Ricerca nella storia.

use serde_json::json;

use super::{Opened, repository_with_a_merge, subjects};

#[tokio::test]
async fn search_marks_rows_or_keeps_only_them() {
    let test = repository_with_a_merge();
    let opened = Opened::new(&test).await;
    let query = json!({ "text": "WORK test" });

    let found = opened.call("history.find", json!({ "query": query })).await;
    assert_eq!(found["rows"], json!([2, 3]));

    let narrowed = opened.rows(json!({ "only": query })).await;
    assert_eq!(subjects(&narrowed), ["Main work", "Side work"]);
    let id = &opened.rows(json!({})).await["rows"][3]["id"];
    let located = opened
        .call(
            "history.locate",
            json!({ "commit": id, "view": { "only": query } }),
        )
        .await;
    assert_eq!(located["row"], 1);

    // Tre cifre sono troppo poche per essere uno SHA.
    for (digits, expected) in [(9, json!([3])), (3, json!([]))] {
        let query = json!({ "text": id.as_str().unwrap()[..digits] });
        let found = opened.call("history.find", json!({ "query": query })).await;
        assert_eq!(found["rows"], expected, "{digits} digits");
    }
    let recent = json!({ "query": { "since": 400, "author": "Test User" } });
    let found = opened.call("history.find", recent).await;
    assert_eq!(found["rows"], json!([0, 1]));
    let authors = opened.call("history.authors", json!({})).await;
    assert_eq!(authors, json!(["Test User"]));
}

/// Più domande sullo stesso percorso arrivano insieme, come fa l'interfaccia.
#[tokio::test]
async fn commits_can_be_found_by_the_path_they_change() {
    let test = repository_with_a_merge();
    test.write("docs/guida è.md", "text");
    test.commit_at("Guide", 600);
    let opened = Opened::new(&test).await;

    let expected = [
        ("Side work.txt", vec!["Side work"]),
        ("docs", vec!["Guide"]),
        ("docs/guida è.md", vec!["Guide"]),
        ("missing", vec![]),
        ("../outside", vec![]),
    ];
    for (path, subjects) in expected {
        let query = json!({ "path": path });
        let find = opened.call("history.find", json!({ "query": query }));
        let rows = opened.subjects(json!({ "only": query }));
        let (found, shown) = tokio::join!(find, rows);
        assert_eq!(found["rows"].as_array().unwrap().len(), subjects.len());
        assert_eq!(shown, subjects, "{path}");
    }

    test.write("docs/other.md", "text");
    test.commit_at("More docs", 700);
    opened.call("refs.list", json!({})).await;
    let query = json!({ "path": "docs", "text": "docs" });
    let shown = opened.subjects(json!({ "only": query })).await;
    assert_eq!(shown, ["More docs"]);
}
