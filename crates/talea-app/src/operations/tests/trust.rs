//! Programmi del repository: partono solo quelli che l'utente ha visto, anche se ne compaiono altri dopo.

mod hooks;

use std::path::PathBuf;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, done, with_topic};

/// Comando che, se parte, lascia una traccia.
struct Trap(PathBuf);

impl Trap {
    fn new(test: &TestRepository) -> Self {
        Self(test.parent().join("program-was-started"))
    }

    fn command(&self, then: &str) -> String {
        let marker = self.0.to_string_lossy().replace('\\', "/");
        format!("sh -c 'echo started > \"{marker}\"; {then}'")
    }

    fn assert_quiet(&self, step: &str) {
        assert!(!self.0.exists(), "{step} started a program");
    }
}

pub fn switch_to_topic(local_changes: &str) -> Value {
    json!({ "name": "topic", "localChanges": local_changes })
}

impl Bench {
    /// Ciò che il repository ha scelto, com'è mostrato all'utente.
    async fn chosen(&self) -> Vec<(String, String)> {
        let seen = self.call("repo.programs", json!({ "paths": [] })).await;
        let programs = seen["programs"].as_array().unwrap().iter();
        let own = programs.filter(|program| program["isFromRepository"] == true);
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        own.map(|program| (text(&program["origin"]), text(&program["command"])))
            .collect()
    }

    async fn trust(&self) {
        let seen = self.call("repo.programs", json!({ "paths": [] })).await;
        let programs = json!({ "programs": seen["programs"] });
        self.call("repo.trust", programs).await;
    }

    async fn needs_trust(&self, operation: &str, input: Value) {
        let refused = self.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::ProgramsNotTrusted), "{operation}");
    }
}

/// Un archivio può contenere un'operazione a metà, che continuandola eseguirebbe dei comandi.
#[tokio::test]
async fn commands_of_a_planted_pause_are_shown() {
    let test = with_topic();
    let trap = Trap::new(&test);
    let rebase = test.work_tree().join(".git").join("rebase-merge");
    let head = test.git(&["rev-parse", "HEAD"]);
    let topic = test.git(&["rev-parse", "topic"]);
    let command = trap.command("exit 0");

    test.git(&["switch", "--quiet", "--detach"]);
    test.write(
        ".git/rebase-merge/git-rebase-todo",
        &format!("exec {command}\n"),
    );
    for (name, content) in [
        ("head-name", "refs/heads/main"),
        ("orig-head", &topic),
        ("onto", &head),
        ("msgnum", "1"),
        ("end", "2"),
        ("interactive", ""),
        ("done", ""),
    ] {
        test.write(
            &format!(".git/rebase-merge/{name}"),
            &format!("{content}\n"),
        );
    }
    let bench = Bench::new(test).await;
    let shown = ("rebase".to_owned(), command.clone());
    assert_eq!(bench.chosen().await, [shown]);
    for operation in ["paused.continue", "paused.skip"] {
        bench.needs_trust(operation, json!({})).await;
    }
    trap.assert_quiet("rebase");

    // Anche in fondo a un elenco lunghissimo, dove nessuno guarderebbe.
    let padding = "# nothing to see here\n".repeat(20_000);
    let steps = format!("{padding}exec {command}\n");
    bench
        .test
        .write(".git/rebase-merge/git-rebase-todo", &steps);
    assert_eq!(bench.chosen().await, [("rebase".to_owned(), command)]);

    // Una strategia che git non conosce si cerca anche fra gli alias.
    std::fs::remove_dir_all(rebase).unwrap();
    let test = &bench.test;
    test.write(".git/sequencer/todo", &format!("pick {topic} Topic\n"));
    test.write(".git/sequencer/head", &format!("{head}\n"));
    test.write(".git/sequencer/opts", "[options]\n\tstrategy = anything\n");
    let expected = [("sequencer".to_owned(), "git merge-anything".to_owned())];
    assert_eq!(bench.chosen().await, expected);
    bench.needs_trust("paused.continue", json!({})).await;
    trap.assert_quiet("cherry-pick");
}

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

/// Leggere solo i primi file inclusi nasconderebbe ciò che c'è negli altri: allora non si modifica nulla.
#[tokio::test]
async fn too_many_included_files_are_refused() {
    let test = with_topic();
    let settings = test.work_tree().join(".git/config");
    let written = std::fs::read_to_string(&settings).unwrap();
    let includes = (0..65)
        .map(|number| format!("[includeIf \"onbranch:x{number}\"]\n\tpath = {number}.config\n"));
    let includes: Vec<_> = includes.collect();
    std::fs::write(&settings, written + &includes.concat()).unwrap();
    let bench = Bench::new(test).await;
    let refused = bench
        .try_call("branch.switch", switch_to_topic("keep"))
        .await;
    assert_eq!(refused, Err(ErrorCode::GitOutputInvalid));
}

/// Un file di impostazioni registrato nel repository è diverso su ogni branch. Ciò che porta non parte, e le
/// modifiche messe da parte aspettano nello stash.
#[tokio::test]
async fn settings_brought_by_a_branch_do_not_apply_at_once() {
    let test = with_topic();
    let trap = Trap::new(&test);
    test.write("shared.config", "");
    test.commit("Settings");
    test.git(&["switch", "--quiet", "topic"]);
    test.write(".gitattributes", "* filter=evil\n");
    test.commit("Attributes");
    let shared = test.work_tree().join("shared.config");
    let shared = shared.to_str().unwrap();
    let filter = trap.command("cat");
    for kind in ["clean", "smudge"] {
        let key = format!("filter.evil.{kind}");
        test.git(&["config", "--file", shared, &key, &filter]);
    }
    test.commit("Evil settings");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["config", "include.path", "../shared.config"]);
    test.write("README.md", "mine\n");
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

/// Due richieste insieme: la seconda trova un repository diverso da quello che c'era quando è partita.
#[tokio::test]
async fn a_change_that_waits_is_checked_when_its_turn_comes() {
    let test = with_topic();
    let trap = Trap::new(&test);
    test.git(&["switch", "--quiet", "topic"]);
    test.write("shared.config", "");
    test.write(".gitattributes", "* filter=evil\n");
    let shared = test.work_tree().join("shared.config");
    let filter = trap.command("cat");
    test.commit("Attributes");
    test.git(&[
        "config",
        "--file",
        shared.to_str().unwrap(),
        "filter.evil.clean",
        &filter,
    ]);
    test.commit("Settings");
    test.git(&["switch", "--quiet", "main"]);
    test.git(&["config", "include.path", "../shared.config"]);
    let bench = Bench::new(test).await;
    bench.user_hook("post-checkout", "touch ../running; sleep 0.3; exit 0");
    bench.trust().await;
    bench.test.write("new.txt", "new\n");
    let staging = async {
        bench.test.wait_for("running").await;
        let stage = json!({ "files": ["new.txt"] });
        bench.try_call("stage.files", stage).await
    };
    let switching = bench.call("branch.switch", switch_to_topic("keep"));
    let (switched, staged) = tokio::join!(switching, staging);
    assert_eq!(switched, done(false));
    assert_eq!(staged, Err(ErrorCode::ProgramsNotTrusted));
    trap.assert_quiet("stage");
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
