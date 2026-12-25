//! Prove sulla storia di repository veri.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_git::SearchEnvironment;
use talea_testkit::TestRepository;

use crate::{App, FolderAccess, Settings};

/// Repository aperto come farebbe un'interfaccia.
struct Opened {
    app: App,
    id: Value,
}

impl Opened {
    async fn new(test: &TestRepository) -> Self {
        let app = App::new(
            SearchEnvironment::from_process(),
            FolderAccess::Everywhere,
            Settings::forgetful(),
        );
        let path = json!({ "path": test.work_tree() });
        let repository = app.call("repo.open", path).await.unwrap();
        let id = repository["id"].clone();
        Self { app, id }
    }

    async fn call(&self, operation: &str, mut input: Value) -> Value {
        input["repository"] = self.id.clone();
        self.app.call(operation, input).await.unwrap()
    }

    async fn rows(&self, view: Value) -> Value {
        let input = json!({ "view": view, "from": 0, "count": 100 });
        self.call("history.rows", input).await
    }

    async fn subjects(&self, view: Value) -> Vec<String> {
        subjects(&self.rows(view).await)
    }
}

fn subjects(history: &Value) -> Vec<String> {
    let rows = history["rows"].as_array().unwrap().iter();
    rows.map(|row| row["subject"].as_str().unwrap().to_owned())
        .collect()
}

fn commit(test: &TestRepository, name: &str, seconds: i64) {
    test.write(&format!("{name}.txt"), name);
    test.commit_at(name, seconds);
}

/// `main` e `side` partono dallo stesso commit; `side` è poi unito a `main`, che va avanti.
///
/// ```text
/// Latest ── Join ── Main work ── Start
///              └─── Side work ──────┘
/// ```
fn repository_with_a_merge() -> TestRepository {
    let test = TestRepository::unborn();
    commit(&test, "Start", 100);
    test.git(&["checkout", "--quiet", "-b", "side"]);
    commit(&test, "Side work", 200);
    test.git(&["checkout", "--quiet", "main"]);
    commit(&test, "Main work", 300);
    test.git(&["merge", "--quiet", "--no-ff", "--no-commit", "side"]);
    test.commit_at("Join", 400);
    commit(&test, "Latest", 500);
    test
}

#[tokio::test]
async fn current_branch_is_a_straight_line_and_merges_join_it() {
    let test = repository_with_a_merge();
    let history = Opened::new(&test).await.rows(json!({})).await;

    assert_eq!(
        subjects(&history),
        ["Latest", "Join", "Main work", "Side work", "Start"]
    );
    let rows = history["rows"].as_array().unwrap().iter();
    let shape: Vec<_> = rows
        .map(|row| {
            (
                row["kind"].clone(),
                row["lane"].clone(),
                row["color"].clone(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        [
            (json!("commit"), json!(0), json!(0)),
            (json!("merge"), json!(0), json!(0)),
            (json!("commit"), json!(0), json!(0)),
            (json!("commit"), json!(1), json!(1)),
            (json!("commit"), json!(0), json!(0)),
        ]
    );
    assert_eq!(history["isComplete"], true);
    assert_eq!(history["rowCount"], 5);
    assert_eq!(history["headRow"], 0);
}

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

#[tokio::test]
async fn new_commits_appear_and_deleted_branches_disappear() {
    let test = TestRepository::unborn();
    commit(&test, "Start", 100);
    let opened = Opened::new(&test).await;
    let before = opened.rows(json!({})).await;
    assert_eq!(subjects(&before), ["Start"]);

    test.git(&["checkout", "--quiet", "-b", "short-lived"]);
    commit(&test, "New", 200);
    opened.call("refs.list", json!({})).await;
    let after = opened.rows(json!({})).await;
    assert_eq!(subjects(&after), ["New", "Start"]);
    assert_ne!(before["revision"], after["revision"]);

    test.git(&["checkout", "--quiet", "main"]);
    test.git(&["branch", "--delete", "--force", "short-lived"]);
    opened.call("refs.list", json!({})).await;
    assert_eq!(opened.subjects(json!({})).await, ["Start"]);
}

#[tokio::test]
async fn unchanged_references_leave_the_rows_valid() {
    let test = repository_with_a_merge();
    let opened = Opened::new(&test).await;
    let before = opened.rows(json!({})).await;
    opened.call("refs.list", json!({})).await;
    let after = opened.rows(json!({})).await;
    assert_eq!(before["revision"], after["revision"]);
}

#[tokio::test]
async fn stashes_hang_from_the_commit_they_were_made_on() {
    let test = TestRepository::unborn();
    commit(&test, "Start", 100);
    test.write("Start.txt", "changed");
    test.git(&["stash", "push", "--quiet", "--message", "Later"]);

    let history = Opened::new(&test).await.rows(json!({})).await;

    assert_eq!(subjects(&history), ["On main: Later", "Start"]);
    let stash = &history["rows"][0];
    assert_eq!(stash["kind"], "stash");
    assert_eq!(
        stash["edges"],
        json!([{ "from": 1, "to": 0, "color": 1, "style": "dashed" }])
    );
}

#[tokio::test]
async fn branches_can_be_hidden_or_seen_alone() {
    let test = TestRepository::unborn();
    commit(&test, "Start", 100);
    test.git(&["checkout", "--quiet", "-b", "feature/one"]);
    commit(&test, "One", 200);
    test.git(&["tag", "on-one"]);
    test.git(&["checkout", "--quiet", "main"]);
    commit(&test, "Main", 300);
    let opened = Opened::new(&test).await;

    let hidden = json!({ "hidden": ["refs/heads/feature/one"] });
    assert_eq!(opened.subjects(hidden).await, ["Main", "Start"]);
    let isolated = json!({ "isolated": "refs/heads/feature/one" });
    assert_eq!(opened.subjects(isolated).await, ["One", "Start"]);
    // Il branch corrente resta in vista anche se viene nascosto: è il punto in cui si lavora.
    let hidden = json!({ "hidden": ["refs/heads/main"] });
    assert_eq!(opened.subjects(hidden).await, ["Main", "One", "Start"]);
}

#[tokio::test]
async fn branches_know_the_color_of_their_line() {
    let test = repository_with_a_merge();
    let opened = Opened::new(&test).await;
    let colors = opened.call("history.colors", json!({})).await;
    assert_eq!(
        colors,
        json!([
            { "branch": "refs/heads/main", "color": 0 },
            { "branch": "refs/heads/side", "color": 1 },
        ])
    );
    let view = json!({ "view": { "isolated": "refs/heads/side" } });
    let colors = opened.call("history.colors", view).await;
    assert_eq!(colors[0]["branch"], "refs/heads/side");
    assert_eq!(colors.as_array().unwrap().len(), 1);
}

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

#[tokio::test]
async fn distances_compare_each_branch_with_the_one_it_follows() {
    let test = TestRepository::unborn();
    commit(&test, "Start", 100);
    test.git(&["checkout", "--quiet", "--track", "-b", "work", "main"]);
    commit(&test, "Mine", 200);
    test.git(&["checkout", "--quiet", "main"]);
    commit(&test, "Theirs", 300);
    commit(&test, "Theirs again", 400);

    let distances = Opened::new(&test)
        .await
        .call("refs.distances", json!({}))
        .await;

    assert_eq!(
        distances,
        json!([{ "branch": "work", "ahead": 1, "behind": 2 }])
    );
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

#[tokio::test]
async fn repository_without_commits_has_no_rows() {
    let test = TestRepository::unborn();
    let opened = Opened::new(&test).await;
    let history = opened.rows(json!({})).await;
    assert_eq!(history["rowCount"], 0);
    assert_eq!(history["isComplete"], true);
    assert_eq!(history["headRow"], Value::Null);
}
