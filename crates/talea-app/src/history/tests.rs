//! Prove sulla storia di repository veri.

mod damaged;
mod search;

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use crate::{App, AppParts, FolderAccess, Settings};

/// Repository aperto come farebbe un'interfaccia.
struct Opened {
    app: App,
    id: Value,
}

impl Opened {
    async fn new(test: &TestRepository) -> Self {
        let app = App::new(AppParts::of_this_computer(
            FolderAccess::Everywhere,
            Settings::forgetful(),
        ));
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

#[tokio::test]
async fn the_current_branch_is_compared_with_any_other() {
    let test = TestRepository::unborn();
    commit(&test, "Start", 100);
    test.git(&["branch", "old"]);
    commit(&test, "Mine", 200);
    test.git(&["checkout", "--quiet", "-b", "far", "old"]);
    commit(&test, "Theirs", 300);
    test.git(&["update-ref", "refs/remotes/origin/far", "far"]);
    test.git(&["checkout", "--quiet", "main"]);
    let opened = Opened::new(&test).await;
    let relation = async |branch: Value| {
        let input = json!({ "branch": branch });
        opened.call("refs.relation", input).await
    };

    let old = relation(json!({ "kind": "local", "name": "old" })).await;
    assert_eq!(old, json!({ "ahead": 1, "behind": 0 }));
    let far = json!({ "kind": "remote", "remote": "origin", "name": "far" });
    assert_eq!(relation(far).await, json!({ "ahead": 1, "behind": 1 }));
    let missing = json!({ "kind": "local", "name": "missing" });
    assert_eq!(relation(missing).await, Value::Null);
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
