//! Abbandonando un rebase, o saltando un suo commit, `git` riscrive tutti i file come nel commit a cui torna. Ciò che
//! ha preso il posto di uno di loro va riconosciuto prima.

use serde_json::json;
use talea_testkit::TestRepository;

use super::bench::{Bench, conflicts, rebase_topic};

const WORK: &str = "an hour of work\n";

/// `main` e `topic` hanno cambiato la stessa riga. Gli altri file sono uguali.
fn with_conflict() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\n");
    test.write("conf/app.ini", "a\nb\nc\n");
    test.commit("Base");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\nc\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\nc\n");
    test.commit("Main");
    test
}

/// Mette qualcosa al posto di un file registrato.
fn replace(test: &TestRepository, name: &str, by: &str) {
    let place = test.work_tree().join(name);
    std::fs::remove_file(&place).unwrap();
    if place.parent() != Some(test.work_tree()) {
        std::fs::remove_dir(place.parent().unwrap()).unwrap();
    }
    if by.ends_with("nested.txt") {
        test.git(&["init", "--quiet", name]);
    }
    test.write(by, WORK);
}

#[tokio::test]
async fn what_replaced_a_file_is_not_deleted() {
    let mut lost = Vec::new();
    for hidden in [None, Some("--assume-unchanged"), Some("--skip-worktree")] {
        for (name, by) in [
            ("README.md", "README.md/inner.txt"),
            ("README.md", "README.md/secret.env"),
            ("README.md", "README.md/nested.txt"),
            ("conf/app.ini", "conf"),
        ] {
            for operation in ["paused.abort", "paused.skip"] {
                let test = with_conflict();
                std::fs::write(test.parent().join("ignored"), "*.env\n").unwrap();
                test.git(&["config", "core.excludesFile", "../ignored"]);
                let bench = Bench::new(test).await;
                let paused = bench.call("rebase.start", rebase_topic("keep")).await;
                assert_eq!(paused, conflicts());
                if let Some(option) = hidden {
                    bench.test.git(&["update-index", option, name]);
                }
                replace(&bench.test, name, by);
                let answer = bench.try_call(operation, json!({})).await;
                let is_there = bench.text(by).as_deref() == Some(WORK);
                let stashed = format!("stash@{{0}}^3:{by}");
                let is_stashed = || {
                    bench.stashes() == 1 && bench.test.git(&["show", &stashed]) == WORK.trim_end()
                };
                if !is_there && !is_stashed() {
                    lost.push(format!("{operation} {hidden:?} {by}: {answer:?}"));
                }
            }
        }
    }
    assert_eq!(lost, Vec::<String>::new());
}
