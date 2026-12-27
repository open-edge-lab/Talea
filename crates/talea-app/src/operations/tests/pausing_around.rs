//! Che cosa può esserci nella cartella durante una pausa senza impedirle di finire.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::abandoning_shapes::{bring_topic, with_a_submodule};
use super::bench::{Bench, blocked, conflicts, merge_topic as merge, side, with_conflict};

/// Un editor annuncia i file nuovi appena li crea (`git add -N`). Git si fermerebbe lì davanti, senza dire perché.
#[tokio::test]
async fn an_announced_file() {
    for (operation, end) in [
        ("merge.start", "paused.abort"),
        ("rebase.start", "paused.abort"),
        ("commit.cherry_pick", "paused.abort"),
        ("commit.cherry_pick", "paused.skip"),
    ] {
        let test = with_conflict();
        let input = bring_topic(&test, operation);
        let bench = Bench::new(test).await;
        assert_eq!(bench.call(operation, input).await, conflicts());
        bench.test.write("notes.txt", "an hour of work\n");
        bench.terminal(&["add", "--intent-to-add", "notes.txt"]);
        bench.call(end, json!({})).await;
        assert_eq!(bench.status().await["paused"], Value::Null, "{operation}");
        let notes = bench.text("notes.txt");
        assert_eq!(notes.as_deref(), Some("an hour of work\n"), "{operation}");
        // Ancora annunciato, e nient'altro.
        let status = bench.test.git(&["status", "--porcelain"]);
        assert_eq!(status.trim_start(), "A notes.txt", "{operation}, {end}");
    }
}

/// Uno che `.gitignore` ignora, e che l'utente ha voluto annunciare lo stesso: se no nessuno lo mostrerebbe più.
#[tokio::test]
async fn an_announced_file_that_is_ignored() {
    let test = with_conflict();
    test.write(".gitignore", "*.log\n");
    test.commit("Ignore");
    let bench = Bench::new(test).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    bench.test.write("wanted.log", "an hour of work\n");
    bench.terminal(&["add", "--force", "--intent-to-add", "wanted.log"]);
    bench.call("paused.abort", json!({})).await;
    let status = bench.test.git(&["status", "--porcelain"]);
    assert_eq!(status.trim_start(), "A wanted.log");
}

/// L'unione toglie `config.env`, e l'utente lo ricrea e lo annuncia. Un abbandono che si ferma non cambia nulla: se in
/// stage tornasse la versione di prima, concludendo l'unione resterebbe nel commit.
#[tokio::test]
async fn an_announced_file_that_the_merge_removes() {
    let test = TestRepository::with_commit();
    for name in ["config.env", "shared.txt"] {
        test.write(name, "old\n");
    }
    test.commit("Files");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.git(&["rm", "--quiet", "config.env"]);
    test.write("shared.txt", "theirs\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "ours\n");
    test.commit("Main");
    let bench = Bench::new(test).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    bench.test.write("config.env", "mine\n");
    bench.terminal(&["add", "--intent-to-add", "config.env"]);
    let status = || bench.test.git(&["status", "--porcelain"]);
    let before = status();
    let outcome = bench.call("paused.abort", json!({})).await;
    assert_eq!(outcome, blocked(&["config.env"]));
    assert_eq!(status(), before);
    assert_eq!(bench.text("config.env").as_deref(), Some("mine\n"));
}

/// Se l'operazione porta un file con lo stesso nome, quello annunciato non viene coperto.
#[tokio::test]
async fn an_announced_file_in_the_way() {
    let test = with_conflict();
    test.git(&["switch", "--quiet", "topic"]);
    test.write("notes.txt", "from the commit\n");
    test.commit("Notes");
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    bench.terminal(&["cherry-pick", "topic~1", "topic"]);
    bench.test.write("notes.txt", "an hour of work\n");
    bench.terminal(&["add", "--intent-to-add", "notes.txt"]);
    let outcome = bench.call("paused.skip", json!({})).await;
    assert_eq!(outcome, blocked(&["notes.txt"]));
    let notes = bench.text("notes.txt");
    assert_eq!(notes.as_deref(), Some("an hour of work\n"));
}

/// Un submodule spostato dall'operazione resta sul commit dov'era, e per git sembra modificato.
#[tokio::test]
async fn a_moved_submodule() {
    for (operation, end) in [
        ("merge.start", "paused.continue"),
        ("commit.cherry_pick", "paused.skip"),
        ("rebase.start", "paused.continue"),
    ] {
        let test = with_a_submodule();
        let input = bring_topic(&test, operation);
        let bench = Bench::new(test).await;
        assert_eq!(bench.call(operation, input).await, conflicts());
        if end == "paused.continue" {
            bench.call("conflict.choose", side("theirs")).await;
        }
        let outcome = bench.call(end, json!({})).await;
        assert_ne!(outcome["kind"], "blocked", "{operation}");
        assert_eq!(bench.status().await["paused"], Value::Null, "{operation}");
    }
}
