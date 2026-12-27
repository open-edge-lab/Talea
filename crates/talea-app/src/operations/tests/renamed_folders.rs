//! Un branch rinomina una cartella, l'altro vi aggiunge un file: git lo porta nella cartella nuova, dove può
//! essercene uno che ignora.

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, done};

const SECRET: &str = "password=mine\n";

/// `main` ha rinominato `old` in `new`, `topic` ha aggiunto `old/secret.env`. L'utente ignora quei file.
fn with_renamed_folder(setting: Option<&str>) -> TestRepository {
    let test = TestRepository::with_commit();
    for name in ["one", "two", "three"] {
        let content = format!("{name}\nof\nmany\nlines\n");
        test.write(&format!("old/{name}.txt"), &content);
    }
    test.commit("Folder");
    std::fs::write(test.parent().join("ignored"), "*.env\n").unwrap();
    let global = test.global_config();
    let global = global.to_str().unwrap();
    test.git(&[
        "config",
        "--file",
        global,
        "core.excludesFile",
        "../ignored",
    ]);
    if let Some(setting) = setting {
        test.git(&["config", "merge.directoryRenames", setting]);
    }
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("old/secret.env", "password=\n");
    test.git(&["add", "--force", "old/secret.env"]);
    test.git(&["commit", "--quiet", "--message", "Example"]);
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["mv", "old", "new"]);
    test.commit("Rename");
    test
}

/// Le operazioni che uniscono i due branch, e quello da cui si parte.
fn ways_to_join(test: &TestRepository) -> [(&'static str, &'static str, Value); 3] {
    let topic = test.git(&["rev-parse", "topic"]);
    let branch = |name: &str| json!({ "kind": "local", "name": name });
    [
        (
            "merge.start",
            "main",
            json!({ "branch": branch("topic"), "localChanges": "keep" }),
        ),
        (
            "commit.cherry_pick",
            "main",
            json!({ "commit": topic, "localChanges": "keep" }),
        ),
        (
            "rebase.start",
            "topic",
            json!({ "onto": branch("main"), "localChanges": "keep" }),
        ),
    ]
}

#[tokio::test]
async fn an_ignored_file_in_a_renamed_folder_survives() {
    for setting in [None, Some("true")] {
        for way in 0..3 {
            let test = with_renamed_folder(setting);
            let (operation, start, input) = ways_to_join(&test)[way].clone();
            test.git(&["switch", "--quiet", start]);
            test.write("new/secret.env", SECRET);
            let bench = Bench::new(test).await;
            bench.call(operation, input).await;
            let name = format!("{operation} with {setting:?}");
            assert_eq!(bench.text("new/secret.env").unwrap(), SECRET, "{name}");
            // Il file dell'altro branch resta dove lui lo ha messo.
            assert_eq!(
                bench.text("old/secret.env").unwrap(),
                "password=\n",
                "{name}"
            );
            bench.call("undo.last", json!({})).await;
            assert_eq!(bench.text("new/secret.env").unwrap(), SECRET, "{name}");
        }
    }
}

/// Se lì non c'è nulla vale ciò che l'utente ha chiesto a git.
#[tokio::test]
async fn new_files_follow_a_renamed_folder() {
    for way in 0..3 {
        let test = with_renamed_folder(Some("true"));
        let (operation, start, input) = ways_to_join(&test)[way].clone();
        test.git(&["switch", "--quiet", start]);
        test.write("elsewhere/secret.env", SECRET);
        let bench = Bench::new(test).await;
        bench.call(operation, input).await;
        assert_eq!(
            bench.text("new/secret.env").unwrap(),
            "password=\n",
            "{operation}"
        );
        assert_eq!(bench.text("old/secret.env"), None, "{operation}");
        assert_eq!(
            bench.text("elsewhere/secret.env").unwrap(),
            SECRET,
            "{operation}"
        );
    }
}

/// Vale anche per i file che i commit successivi portano al loro posto: come all'inizio, non coprono nulla.
#[tokio::test]
async fn a_file_that_appears_during_a_rebase_is_not_covered() {
    let test = with_renamed_folder(Some("true"));
    let example = test.git(&["rev-parse", "topic"]);
    test.git(&["switch", "--quiet", "topic"]);
    test.git(&["reset", "--quiet", "--hard", "HEAD~1"]);
    test.write("README.md", "topic\n");
    test.commit("Conflict");
    test.git(&["cherry-pick", &example]);
    test.git(&["switch", "--quiet", "main"]);
    test.write("README.md", "main\n");
    test.commit("Other side");
    test.git(&["switch", "--quiet", "topic"]);
    let bench = Bench::new(test).await;
    let onto = json!({ "kind": "local", "name": "main" });
    let input = json!({ "onto": onto, "localChanges": "keep" });
    bench.call("rebase.start", input).await;
    let side = json!({ "path": "README.md", "side": "theirs" });
    bench.call("conflict.choose", side).await;
    // La cartella `old` non c'è più, ma il prossimo commit ci scriverà.
    bench.test.write("old/secret.env", SECRET);
    let refused = bench.try_call("paused.continue", json!({})).await;
    assert_eq!(refused, Err(ErrorCode::FilesInTheWay));
    assert_eq!(bench.text("old/secret.env").unwrap(), SECRET);
    std::fs::remove_file(bench.test.work_tree().join("old/secret.env")).unwrap();
    let continued = bench.call("paused.continue", json!({})).await;
    assert_eq!(continued, done(false));
    assert_eq!(bench.subjects().split(", ").next(), Some("Example"));
}

/// Il file ignorato compare mentre il rebase è in pausa su un commit precedente.
#[tokio::test]
async fn an_ignored_file_survives_a_rebase_that_goes_on() {
    let test = with_renamed_folder(Some("true"));
    // Prima dell'esempio, un commit che va in conflitto con `main`.
    let example = test.git(&["rev-parse", "topic"]);
    test.git(&["switch", "--quiet", "topic"]);
    test.git(&["reset", "--quiet", "--hard", "HEAD~1"]);
    test.write("README.md", "topic\n");
    test.commit("Conflict");
    test.git(&["cherry-pick", &example]);
    test.git(&["switch", "--quiet", "main"]);
    test.write("README.md", "main\n");
    test.commit("Other side");
    test.git(&["switch", "--quiet", "topic"]);
    let bench = Bench::new(test).await;
    let onto = json!({ "kind": "local", "name": "main" });
    let input = json!({ "onto": onto, "localChanges": "keep" });
    assert_eq!(
        bench.call("rebase.start", input).await,
        json!({ "kind": "conflicts" })
    );
    let side = json!({ "path": "README.md", "side": "theirs" });
    bench.call("conflict.choose", side).await;
    bench.test.write("new/secret.env", SECRET);
    bench.call("paused.continue", json!({})).await;
    assert_eq!(bench.text("new/secret.env").unwrap(), SECRET);
    assert_eq!(bench.text("old/secret.env").unwrap(), "password=\n");
}

/// `topic` ha rinominato la cartella in cui `main` ha aggiunto un file: git porta anche quello nella cartella nuova. Se
/// poi un hook rifiuta tutto, il file torna dov'era.
#[tokio::test]
async fn my_files_come_back_from_a_renamed_folder() {
    for (operation, hook) in [
        ("merge.start", "pre-merge-commit"),
        ("commit.cherry_pick", "prepare-commit-msg"),
        ("rebase.start", "prepare-commit-msg"),
    ] {
        let test = with_renamed_folder(Some("true"));
        test.git(&["switch", "--quiet", "topic"]);
        // Questo git non lo ignora.
        test.git(&["mv", "old/secret.env", "old/mine.txt"]);
        test.git(&["commit", "--quiet", "--amend", "--no-edit"]);
        test.write("last.txt", "last\n");
        test.commit("Last");
        let mut input = match operation {
            "merge.start" => json!({ "branch": { "kind": "local", "name": "main" } }),
            "rebase.start" => json!({ "onto": { "kind": "local", "name": "main" } }),
            _ => json!({ "commit": test.git(&["rev-parse", "main"]) }),
        };
        input["localChanges"] = json!("keep");
        let bench = Bench::new(test).await;
        bench.user_hook(hook, "exit 1");
        let before = bench.picture();
        let outcome = bench.try_call(operation, input).await;
        let is_refused = outcome.as_ref().is_ok_and(|it| it["kind"] == "refused");
        assert!(outcome.is_err() || is_refused, "{operation}: {outcome:?}");
        assert_eq!(bench.picture(), before, "{operation}");
    }
}
