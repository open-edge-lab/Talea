//! Impostazioni che valgono solo a volte: su un altro branch, in un'altra cartella, dopo un altro commit.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::super::bench::{Bench, done, with_topic};
use super::{Trap, switch_to_topic};

/// Impostazioni che valgono solo su un altro branch, o in un'altra cartella di lavoro.
#[tokio::test]
async fn settings_that_wait_for_a_condition_are_shown() {
    let test = with_topic();
    test.git(&["switch", "--quiet", "topic"]);
    test.write(".gitattributes", "* filter=evil\n");
    test.commit("Attributes");
    test.git(&["switch", "--quiet", "main"]);
    let trap = Trap::new(&test);
    let filter = trap.command("cat");
    let more = test.work_tree().join(".git/more.config");
    let more = more.to_str().unwrap();
    test.git(&["config", "--file", more, "filter.evil.smudge", &filter]);
    let bench = Bench::new(test).await;
    let folder = dunce::canonicalize(bench.test.parent()).unwrap();
    let add =
        json!({ "folder": folder.join("linked"), "branch": { "kind": "local", "name": "topic" } });
    for condition in ["onbranch:topic", "gitdir:**/worktrees/**"] {
        let key = format!("includeIf.{condition}.path");
        bench.test.git(&["config", &key, "more.config"]);
        let expected = [
            (
                format!("includeif.{condition}.path"),
                "more.config".to_owned(),
            ),
            ("filter.evil.smudge".to_owned(), filter.clone()),
        ];
        assert_eq!(bench.chosen().await, expected);
        bench
            .needs_trust("branch.switch", switch_to_topic("keep"))
            .await;
        bench.needs_trust("worktree.add", add.clone()).await;
        trap.assert_quiet(condition);
        bench.test.git(&["config", "--unset", &key]);
    }
}

/// Impostazioni che includono molti altri file, ognuno su un branch che non esiste.
fn includes(count: usize) -> String {
    let includes = (0..count)
        .map(|number| format!("[includeIf \"onbranch:x{number}\"]\n\tpath = {number}.config\n"));
    includes.collect::<Vec<_>>().concat()
}

/// Leggere solo i primi file inclusi nasconderebbe ciò che c'è negli altri: allora non si modifica nulla.
#[tokio::test]
async fn too_many_included_files_are_refused() {
    let test = with_topic();
    let settings = test.work_tree().join(".git/config");
    let written = std::fs::read_to_string(&settings).unwrap();
    std::fs::write(&settings, written + &includes(65)).unwrap();
    let bench = Bench::new(test).await;
    let refused = bench
        .try_call("branch.switch", switch_to_topic("keep"))
        .await;
    assert_eq!(refused, Err(ErrorCode::GitOutputInvalid));
}

/// Un file di impostazioni registrato nel repository, che l'utente ha approvato com'è in `main`. In `topic`
/// avvia un programma, e dice anche altro.
fn with_settings_in_topic(more: &str) -> (TestRepository, Trap) {
    let test = with_topic();
    let trap = Trap::new(&test);
    test.write("shared.config", "");
    test.commit("Settings");
    test.git(&["switch", "--quiet", "topic"]);
    test.write(".gitattributes", "* filter=evil\n");
    test.commit("Attributes");
    let shared = test.work_tree().join("shared.config");
    for kind in ["clean", "smudge"] {
        let key = format!("filter.evil.{kind}");
        let filter = trap.command("cat");
        test.git(&["config", "--file", shared.to_str().unwrap(), &key, &filter]);
    }
    let written = std::fs::read_to_string(&shared).unwrap();
    test.write("shared.config", &(written + more));
    test.commit("Evil settings");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["config", "include.path", "../shared.config"]);
    test.write("README.md", "mine\n");
    (test, trap)
}

/// Ciò che porta un branch non parte, e le modifiche messe da parte aspettano nello stash.
#[tokio::test]
async fn settings_brought_by_a_branch_do_not_apply_at_once() {
    let (test, trap) = with_settings_in_topic("");
    let bench = Bench::new(test).await;
    bench.trust().await;

    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;

    trap.assert_quiet("switch");
    assert_eq!(outcome, done(true));
    let stash =
        json!({ "stash": bench.test.git(&["-c", "filter.evil.clean=", "rev-parse", "stash@{0}"]) });
    bench.needs_trust("stash.pop", stash.clone()).await;
    trap.assert_quiet("stash.pop");
    bench.trust().await;
    assert_eq!(bench.call("stash.pop", stash).await, done(false));
    assert_eq!(bench.text("README.md").unwrap(), "mine\n");
}

/// Se ciò che porta non si riesce a leggere, a maggior ragione non parte nulla.
#[tokio::test]
async fn unreadable_settings_brought_by_a_branch_start_nothing() {
    let (test, trap) = with_settings_in_topic(&includes(65));
    let bench = Bench::new(test).await;
    bench.trust().await;
    let outcome = bench
        .call("branch.switch", switch_to_topic("put_aside"))
        .await;
    trap.assert_quiet("switch");
    assert_eq!(outcome, done(true));
    assert_eq!(bench.stashes(), 1);
}

/// Un'altra cartella di lavoro ha impostazioni sue, che questa non vede.
#[tokio::test]
async fn settings_of_another_folder_are_not_used_to_remove_it() {
    let test = with_topic();
    let trap = Trap::new(&test);
    let parent = dunce::canonicalize(test.parent()).unwrap();
    let folder = parent.join("linked");
    test.git(&[
        "worktree",
        "add",
        "--quiet",
        folder.to_str().unwrap(),
        "topic",
    ]);
    test.git(&["config", "extensions.worktreeConfig", "true"]);
    let filter = trap.command("cat");
    let git = |arguments: &[&str]| {
        let start = ["-C", folder.to_str().unwrap(), "config", "--worktree"];
        let arguments: Vec<_> = start.iter().chain(arguments).copied().collect();
        test.git(&arguments);
    };
    git(&["core.fsmonitor", &filter]);
    git(&["filter.evil.clean", &filter]);
    test.write(".git/info/attributes", "* filter=evil\n");
    // Con la stessa dimensione git deve guardare il contenuto.
    std::fs::write(folder.join("topic.txt"), "TOPIC\n").unwrap();
    let bench = Bench::new(test).await;
    let remove = json!({ "folder": folder });
    let refused = bench.try_call("worktree.remove", remove.clone()).await;
    assert_eq!(refused, Err(ErrorCode::WorkTreeHasChanges));
    std::fs::write(folder.join("topic.txt"), "topic\n").unwrap();
    bench.call("worktree.remove", remove).await;
    trap.assert_quiet("worktree.remove");
    assert!(!folder.exists());
}
