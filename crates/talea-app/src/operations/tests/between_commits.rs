//! Pause fra un commit e l'altro, e operazioni che si fermano senza conflitti.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::bench::{
    Bench, abandoned, blocked, conflicts, done, merge_topic as merge, side, with_conflict,
    with_topic,
};

/// Una serie copiata dal terminale contiene un'unione: git non sa rispetto a quale genitore copiarla, e la
/// seconda volta la salterebbe senza dirlo.
#[tokio::test]
async fn a_merge_in_a_series_is_left_out_only_on_request() {
    let test = with_topic();
    test.git(&["switch", "--quiet", "--create", "side", "topic~1"]);
    test.write("side.txt", "side\n");
    test.commit("Side");
    test.git(&["switch", "--quiet", "topic"]);
    test.git(&["merge", "--quiet", "--no-edit", "side"]);
    test.write("last.txt", "last\n");
    test.commit("Last");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "MAIN\nb\n");
    test.commit("Main");
    let bench = Bench::new(test).await;
    bench.terminal(&["cherry-pick", "topic~2", "topic~1", "topic"]);
    bench.call("conflict.choose", side("theirs")).await;

    let first = bench.call("paused.continue", json!({})).await;
    assert_eq!(first, json!({ "kind": "paused" }));
    let paused = bench.status().await["paused"].clone();
    for _ in 0..2 {
        let refused = bench.try_call("paused.continue", json!({})).await;
        assert_eq!(refused, Err(ErrorCode::GitCommandFailed));
        assert_eq!(bench.status().await["paused"], paused);
    }
    assert_eq!(bench.call("paused.skip", json!({})).await, done(false));
    assert_eq!(bench.subjects(), "Last, Topic, Main, Second, First commit");
}

/// Un controllo (`--exec`) fallisce: l'utente corregge, registra la correzione e va avanti.
#[tokio::test]
async fn a_correction_after_a_failed_check_can_be_committed() {
    let test = with_topic();
    test.write("main.txt", "wrong\n");
    test.commit("One");
    test.write("two.txt", "two\n");
    test.commit("Two");
    let script = "#!/bin/sh\ngrep -q right main.txt\n";
    std::fs::write(test.parent().join("check.sh"), script).unwrap();
    let bench = Bench::new(test).await;
    bench.terminal(&["rebase", "--exec", "sh ../check.sh", "topic"]);
    bench.trust().await;
    bench.test.write("main.txt", "right\n");
    // La correzione non appartiene a nessuno dei due commit fra cui ci si è fermati.
    let stage = json!({ "files": ["main.txt"] });
    for _ in 0..2 {
        let outcome = bench.call("paused.continue", json!({})).await;
        assert_eq!(outcome, blocked(&["main.txt"]));
        bench.call("stage.files", stage.clone()).await;
    }
    let commit = json!({ "message": "Fix", "files": [] });
    let created = bench.call("commit.create", commit).await;
    assert_eq!(created["kind"], "created");
    // Per tornare indietro si abbandona il rebase.
    assert_eq!(bench.next_undo().await, Value::Null);
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    let expected = "Two, Fix, One, Topic, Second, First commit";
    assert_eq!(bench.subjects(), expected);
}

/// Saltare un commit quando si è cambiato ancora un file che aveva portato.
#[tokio::test]
async fn skipping_names_the_files_that_stop_it() {
    let test = with_conflict();
    let topic = test.git(&["rev-parse", "topic"]);
    let bench = Bench::new(test).await;
    let copy = json!({ "commit": topic, "localChanges": "keep" });
    bench.call("commit.cherry_pick", copy).await;
    bench.test.write("topic.txt", "topic, changed\n");
    let outcome = bench.try_call("paused.skip", json!({})).await;
    assert_eq!(outcome, Ok(blocked(&["topic.txt"])));
}

/// Il commit dopo quello saltato cambia un file che l'utente ha messo in stage durante la pausa.
#[tokio::test]
async fn the_next_commit_does_not_cover_a_staged_file() {
    let test = with_conflict();
    test.git(&["switch", "--quiet", "topic"]);
    test.write("README.md", "from the second commit\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "main"]);
    let bench = Bench::new(test).await;
    bench.terminal(&["cherry-pick", "topic~1", "topic"]);
    bench.test.write("README.md", "mine\n");
    bench.terminal(&["add", "README.md"]);
    let outcome = bench.try_call("paused.skip", json!({})).await;
    assert_eq!(outcome, Ok(blocked(&["README.md"])));
    assert_eq!(bench.text("README.md").as_deref(), Some("mine\n"));
    assert_eq!(bench.trashed(), "");
}

/// Un rebase che si ferma per delle modifiche nate nel frattempo dice quali sono.
#[tokio::test]
async fn a_rebase_names_the_files_that_stop_it() {
    let test = with_conflict();
    test.write("last.txt", "last\n");
    test.commit("Last");
    // Il controllo modifica un file, come un formattatore.
    let script = "#!/bin/sh\necho formatted > README.md\n";
    std::fs::write(test.parent().join("check.sh"), script).unwrap();
    let bench = Bench::new(test).await;
    bench.terminal(&["rebase", "--exec", "sh ../check.sh", "topic"]);
    bench.trust().await;
    bench.call("conflict.choose", side("theirs")).await;
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, blocked(&["README.md"]));
}

/// Un'unione cominciata in una finestra di Talea e conclusa in un'altra.
#[tokio::test]
async fn two_windows_share_a_pause() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let first = Bench::new(test).await;
    assert_eq!(
        first.call("merge.start", merge("put_aside")).await,
        conflicts()
    );
    first.call("conflict.choose", side("ours")).await;
    // La seconda finestra è un altro processo: conosce solo ciò che è scritto nel repository.
    let second = first.restarted().await;
    assert_eq!(second.call("paused.continue", json!({})).await, done(false));
    assert_eq!(second.text("README.md").unwrap(), "mine\n");
    assert_eq!(second.call("waiting.read", json!({})).await, Value::Null);
}

/// Una pausa in ogni cartella, ognuna con il suo lavoro da parte.
#[tokio::test]
async fn each_linked_folder_has_its_own_pause() {
    let test = with_conflict();
    test.write("README.md", "mine\n");
    let first = Bench::new(test).await;
    let folder = dunce::canonicalize(first.test.parent())
        .unwrap()
        .join("other");
    let path = folder.to_str().unwrap().to_owned();
    first
        .test
        .git(&["worktree", "add", "--quiet", "-b", "other", &path, "main"]);
    assert_eq!(
        first.call("merge.start", merge("put_aside")).await,
        conflicts()
    );
    // La seconda cartella si apre nello stesso Talea.
    let opened = first
        .call_general("repo.open", json!({ "path": folder }))
        .await
        .unwrap();
    std::fs::write(folder.join("README.md"), "theirs\n").unwrap();
    let call = async |name: &str, mut input: Value| {
        input["repository"] = opened["id"].clone();
        first.call_general(name, input).await.unwrap()
    };
    assert_eq!(call("merge.start", merge("put_aside")).await, conflicts());
    assert_eq!(first.stashes(), 2);
    first.call("conflict.choose", side("ours")).await;
    assert_eq!(first.call("paused.continue", json!({})).await, done(false));
    assert_eq!(first.text("README.md").unwrap(), "mine\n");
    assert_eq!(first.stashes(), 1);
    let status = call("repo.status", json!({})).await;
    call("conflict.choose", side("theirs")).await;
    let outcome = call("paused.abort", json!({ "paused": status["paused"] })).await;
    assert_eq!(outcome, abandoned(false));
    let readme = std::fs::read_to_string(folder.join("README.md")).unwrap();
    assert_eq!(readme, "theirs\n");
    assert_eq!(first.stashes(), 0);
}
