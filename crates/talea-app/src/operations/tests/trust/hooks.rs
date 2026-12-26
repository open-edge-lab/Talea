//! Hook: si riconoscono anche dal contenuto, e quelli portati da un altro branch non partono subito.

use serde_json::json;
use talea_testkit::{TestRepository, link_folder, write_script};

use super::super::bench::{Bench, done, with_topic};
use super::{Trap, switch_to_topic};

fn write_hook(test: &TestRepository, path: &str, commands: &str) {
    write_script(&test.work_tree().join(path), commands);
}

/// Hook tenuti fra i file del repository: quelli di un altro branch non partono appena ci si passa.
#[tokio::test]
async fn hooks_brought_by_a_branch_do_not_run_at_once() {
    let test = with_topic();
    let trap = Trap::new(&test);
    write_hook(&test, ".githooks/pre-commit", "exit 0");
    test.commit("Hooks");
    test.git(&["switch", "--quiet", "topic"]);
    write_hook(&test, ".githooks/pre-commit", &trap.command("exit 0"));
    write_hook(&test, ".githooks/post-checkout", &trap.command("exit 0"));
    test.commit("Other hooks");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["config", "core.hooksPath", ".githooks"]);
    let bench = Bench::new(test).await;
    bench
        .needs_trust("branch.switch", switch_to_topic("keep"))
        .await;
    bench.trust().await;

    assert_eq!(
        bench.call("branch.switch", switch_to_topic("keep")).await,
        done(false)
    );

    trap.assert_quiet("switch");
    let commit = json!({ "message": "New", "files": [] });
    bench.needs_trust("commit.create", commit).await;
    trap.assert_quiet("commit");
    // Una volta visti valgono, e valgono ancora quelli di prima.
    bench.trust().await;
    bench.test.write("README.md", "changed\n");
    let commit = json!({ "message": "New", "files": ["README.md"] });
    bench.call("commit.create", commit).await;
    assert!(trap.0.exists(), "an approved hook did not run");
    std::fs::remove_file(&trap.0).unwrap();
    let main = json!({ "name": "main", "localChanges": "keep" });
    assert_eq!(bench.call("branch.switch", main).await, done(false));
    bench.test.write("README.md", "changed\n");
    let stage = json!({ "files": ["README.md"] });
    bench.call("stage.files", stage).await;
}

/// La cartella degli hook può essere un collegamento verso una che ha solo un altro branch.
#[tokio::test]
async fn a_link_in_the_place_of_the_hooks_is_shown() {
    let test = with_topic();
    let trap = Trap::new(&test);
    test.git(&["switch", "--quiet", "topic"]);
    write_hook(&test, "githooks/post-checkout", &trap.command("exit 0"));
    test.commit("Hooks");
    link_folder(
        &test.work_tree().join("githooks"),
        &test.work_tree().join(".git").join("hooks"),
    );
    test.git(&["-c", "core.hooksPath=none", "switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    let expected = [("hooks".to_owned(), ".git/hooks".to_owned())];
    assert_eq!(bench.chosen().await, expected);
    bench
        .needs_trust("branch.switch", switch_to_topic("keep"))
        .await;
    // Anche a chi si fida, gli hook si mostrano prima di farli partire.
    bench.trust().await;
    assert_eq!(
        bench.call("branch.switch", switch_to_topic("keep")).await,
        done(false)
    );
    trap.assert_quiet("switch");
    let expected = [(
        "hooks/post-checkout".to_owned(),
        ".git/hooks/post-checkout".to_owned(),
    )];
    assert_eq!(bench.chosen().await, expected);
}

/// Chi tiene gli hook in una cartella relativa la cerca in ogni repository: ciò che trova è del repository.
#[tokio::test]
async fn hooks_found_with_a_relative_path_belong_to_the_repository() {
    let test = TestRepository::with_commit();
    let trap = Trap::new(&test);
    write_hook(&test, ".githooks/pre-commit", &trap.command("exit 0"));
    let global = test.global_config();
    let global = global.to_str().unwrap();
    test.git(&["config", "--file", global, "core.hooksPath", ".githooks"]);
    let bench = Bench::new(test).await;
    let hook = (
        "hooks/pre-commit".to_owned(),
        ".githooks/pre-commit".to_owned(),
    );
    assert_eq!(bench.chosen().await, [hook]);
    let commit = json!({ "message": "New", "files": [".githooks/pre-commit"] });
    bench.needs_trust("commit.create", commit).await;
    trap.assert_quiet("commit");
}
