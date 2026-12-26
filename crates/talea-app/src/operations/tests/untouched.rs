//! File che git può raggiungere, ma che l'utente non ha chiesto di cambiare.

use serde_json::json;
#[cfg(windows)]
use talea_testkit::link_folder;

use super::bench::{Bench, done, with_topic, with_two_stories};
use super::trust::switch_to_topic;

/// Git si può configurare perché entri sempre nei submodule. Scartando le modifiche si scartano solo quelle
/// che si vedono.
#[tokio::test]
async fn work_inside_a_submodule_is_not_discarded() {
    let test = with_two_stories();
    let global = test.global_config();
    let global = global.to_str().unwrap().to_owned();
    test.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "--quiet",
        "add",
        "./",
        "module",
    ]);
    test.commit("Submodule");
    test.git(&["config", "--file", &global, "submodule.recurse", "true"]);
    test.write("module/README.md", "a day of work\n");
    test.write("README.md", "changed\n");
    let bench = Bench::new(test).await;
    bench.call("discard.all", json!({})).await;
    assert_eq!(bench.text("module/README.md").unwrap(), "a day of work\n");
    assert_eq!(bench.text("README.md").unwrap(), "first\n");
    bench.call("undo.last", json!({})).await;
    bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    assert_eq!(bench.text("module/README.md").unwrap(), "a day of work\n");
}

/// Di un file si può chiedere a git di ignorare le modifiche: non le mostra, quindi non vanno scartate.
#[tokio::test]
async fn hidden_changes_are_not_discarded() {
    for flag in ["--assume-unchanged", "--skip-worktree"] {
        let test = with_topic();
        test.write("config.local", "password=\n");
        test.commit("Settings");
        test.git(&["branch", "--force", "topic"]);
        test.git(&["update-index", flag, "config.local"]);
        test.write("config.local", "password=mine\n");
        test.write("README.md", "changed\n");
        let bench = Bench::new(test).await;
        bench.call("discard.all", json!({})).await;
        assert_eq!(
            bench.text("config.local").unwrap(),
            "password=mine\n",
            "{flag}"
        );
        bench.call("undo.last", json!({})).await;
        let outcome = bench
            .call("branch.switch", switch_to_topic("put_aside"))
            .await;
        assert_eq!(outcome, done(false));
        assert_eq!(
            bench.text("config.local").unwrap(),
            "password=mine\n",
            "{flag}"
        );
        assert_eq!(bench.text("README.md").unwrap(), "changed\n");
    }
}

/// Una cartella può essere una giunzione, che porta altrove: quei file non sono del repository.
#[cfg(windows)]
#[tokio::test]
async fn files_behind_a_junction_are_not_touched() {
    let test = with_topic();
    let outside = test.parent().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("precious.txt"), "precious\n").unwrap();
    link_folder(&outside, &test.work_tree().join("library"));
    test.write("README.md", "changed\n");
    let bench = Bench::new(test).await;
    let precious = || std::fs::read_to_string(outside.join("precious.txt")).ok();
    bench.call("discard.all", json!({})).await;
    assert_eq!(precious().as_deref(), Some("precious\n"));
    bench.call("undo.last", json!({})).await;
    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    assert_eq!(outcome, done(false));
    assert_eq!(precious().as_deref(), Some("precious\n"));
    assert_eq!(bench.text("README.md").unwrap(), "changed\n");
    assert!(bench.test.work_tree().join("library").exists());
}
