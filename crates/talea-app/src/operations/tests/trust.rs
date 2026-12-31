//! Programmi del repository: partono solo quelli che l'utente ha visto, anche se ne compaiono altri dopo.

mod arriving;
mod arriving_settings;
mod hooks;
mod planted;
mod settings;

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

    pub async fn trust(&self) {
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

/// Due richieste insieme: la seconda trova un repository diverso da quello che c'era quando è partita.
#[tokio::test]
async fn a_change_that_waits_is_checked_when_its_turn_comes() {
    let test = with_topic();
    let trap = Trap::new(&test);
    test.git(&["switch", "--quiet", "topic"]);
    test.write("shared.config", "");
    test.write(".gitattributes", "* filter=evil\nslow.txt filter=slow\n");
    test.write("slow.txt", "slow\n");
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
    // Un filtro dell'utente, che lavora mentre arrivano i file.
    let slow = "sh -c 'touch ../running; sleep 0.3; cat'";
    let user = bench.test.global_config();
    let user = ["config", "--file", user.to_str().unwrap()];
    bench
        .test
        .git(&[&user[..], &["filter.slow.smudge", slow]].concat());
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
