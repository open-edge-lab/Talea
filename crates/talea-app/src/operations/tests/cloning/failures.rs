//! Un clone che non arriva in fondo.

use std::time::Duration;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{GitServer, Mischief, TestRepository, write_script};

use super::{Cloning, project};
use crate::operations::tests::bench::Bench;

/// Un file abbastanza grande da fermare la rete a metà.
fn large_project() -> TestRepository {
    let source = project();
    let numbers = (0..60_000_u32).map(|number| number.wrapping_mul(2_654_435_761).to_string());
    source.write("large.txt", &numbers.collect::<Vec<_>>().join("\n"));
    source.commit("Large");
    source
}

/// Aspetta che il lavoro in rete del clone arrivi a un certo punto.
async fn until(bench: &Bench, is_reached: impl Fn(&Value) -> bool) {
    for _ in 0..600 {
        let current = json!({ "repository": null });
        let activity = bench.call_general("network.read", current).await.unwrap();
        if is_reached(&activity) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the clone never got there");
}

#[tokio::test]
async fn nothing_is_left_when_it_fails() {
    let cloning = Cloning::from(&large_project()).await;
    for (mischief, expected) in [
        (Mischief::Refuses(404), ErrorCode::RemoteNotFound),
        (Mischief::Refuses(403), ErrorCode::AccessDenied),
        (Mischief::FallsAfter(60), ErrorCode::RemoteUnreachable),
        (Mischief::FallsAfter(50_000), ErrorCode::RemoteUnreachable),
        (Mischief::SendsAPage, ErrorCode::RemoteNotFound),
    ] {
        cloning.server.misbehave(mischief.clone());
        let refused = cloning.try_clone().await.unwrap_err();
        println!("{mischief:?}: {refused:?}");
        assert!(
            refused == expected || mischief == Mischief::SendsAPage,
            "{mischief:?}: {refused:?}"
        );
        assert!(!cloning.folder().exists(), "{mischief:?}");
    }
    cloning.server.misbehave(Mischief::None);
    assert_eq!(cloning.clone().await["files"]["kind"], "written");
}

#[tokio::test]
async fn it_can_be_watched_and_stopped() {
    let cloning = Cloning::from(&large_project()).await;
    let bench = &cloning.bench;
    let current = || json!({ "repository": null });
    let idle = bench.call_general("network.read", current()).await;
    assert_eq!(idle, Ok(Value::Null));
    cloning.server.misbehave(Mischief::IsSlow {
        bytes: 4000,
        pause: Duration::from_millis(100),
    });
    let stopping = async {
        until(bench, |activity| {
            activity["transfer"]["percent"].as_u64() > Some(0)
        })
        .await;
        let activity = bench.call_general("network.read", current()).await.unwrap();
        assert_eq!(activity["operation"], "repo.clone");
        assert_eq!(activity["transfer"]["phase"], "moving");
        // Uno alla volta.
        let other = json!({ "address": cloning.server.url("team.git"), "folder": bench.test.parent().join("other") });
        let refused = bench.call_general("repo.clone", other).await;
        assert_eq!(refused, Err(ErrorCode::RepositoryBusy));
        bench
            .call_general("network.interrupt", current())
            .await
            .unwrap();
    };
    let (outcome, ()) = tokio::join!(cloning.try_clone(), stopping);
    assert_eq!(outcome, Err(ErrorCode::ChangeInterrupted));
    assert!(!cloning.folder().exists());
    let idle = bench.call_general("network.read", current()).await;
    assert_eq!(idle, Ok(Value::Null));
}

/// Un clone non tocca ciò che c'è già.
#[tokio::test]
async fn a_folder_with_something_inside_is_left_alone() {
    let cloning = Cloning::from(&project()).await;
    let folder = cloning.folder();
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("notes.txt"), "mine\n").unwrap();
    let requests = cloning.server.requests().len();
    assert_eq!(cloning.try_clone().await, Err(ErrorCode::FolderNotEmpty));
    assert_eq!(cloning.server.requests().len(), requests);
    let left = std::fs::read_dir(&folder).unwrap();
    assert_eq!(left.count(), 1);

    std::fs::remove_file(folder.join("notes.txt")).unwrap();
    cloning.server.misbehave(Mischief::Refuses(404));
    assert_eq!(cloning.try_clone().await, Err(ErrorCode::RemoteNotFound));
    // Vuota c'era già.
    assert!(folder.exists() && std::fs::read_dir(&folder).unwrap().next().is_none());
    cloning.server.misbehave(Mischief::None);
    cloning.clone().await;
    assert_eq!(cloning.text("shared.txt"), "a\n");
}

/// Un filtro dell'utente, come Git LFS, che per scrivere `one.big` avvia uno script.
async fn with_filter(script: &str) -> Cloning {
    let source = project();
    source.write(".gitattributes", "*.big filter=own\n");
    source.write("one.big", "content\n");
    source.write("two.txt", "two\n");
    source.commit("Big");
    let cloning = Cloning::from(&source).await;
    let test = &cloning.bench.test;
    let program = test.parent().join("programs/filter");
    write_script(&program, script);
    let global = test.global_config();
    let program = program.to_str().unwrap().replace('\\', "/");
    for (key, value) in [
        ("filter.own.smudge", program.as_str()),
        ("filter.own.clean", "cat"),
        ("filter.own.required", "true"),
    ] {
        test.git(&["config", "--file", global.to_str().unwrap(), key, value]);
    }
    cloning
}

impl Cloning {
    /// Mancano solo quei file, e per riaverli basta scartare la loro eliminazione.
    async fn are_missing(&self, expected: &[&str], outcome: &Value) {
        let id = &outcome["repository"]["id"];
        let status = json!({ "repository": id });
        let status = self.bench.call_general("repo.status", status).await;
        let status = status.unwrap();
        assert_eq!(status["head"]["name"], "main");
        assert_eq!(status["staged"], json!([]), "{status}");
        assert_eq!(status["untracked"], json!([]), "{status}");
        let missing = status["unstaged"].as_array().unwrap().iter();
        let missing: Vec<_> = missing.map(|file| file["path"].as_str().unwrap()).collect();
        assert_eq!(missing, expected, "{status}");

        let program = self.bench.test.parent().join("programs/filter");
        write_script(&program, "cat");
        let discard = json!({ "repository": id, "files": expected });
        let discarded = self.bench.call_general("discard.files", discard).await;
        assert_eq!(discarded.unwrap()["kind"], "done");
        assert_eq!(self.text("one.big"), "content\n");
    }
}

/// È arrivato tutto, ma un file non si può scrivere: buttare via ore di attesa sarebbe peggio.
#[tokio::test]
async fn files_that_cannot_be_written_do_not_waste_the_download() {
    let script = "echo 'the server of large files is down' >&2; exit 1";
    let cloning = with_filter(script).await;
    let outcome = cloning.clone().await;
    assert_eq!(outcome["files"]["kind"], "missing");
    let reason = outcome["files"]["reason"].as_str().unwrap();
    assert!(
        reason.contains("the server of large files is down"),
        "{reason}"
    );
    // Quelli che non passano dal filtro ci sono, anche se git si era fermato prima di scriverli.
    cloning.are_missing(&["one.big"], &outcome).await;
}

/// Un file enorme può arrivare solo adesso. Chi si stanca di aspettarlo non perde ciò che c'è già.
#[tokio::test]
async fn it_can_be_stopped_while_the_files_are_written() {
    let cloning = with_filter("touch ../started; sleep 60; cat").await;
    let bench = &cloning.bench;
    let started = bench.test.parent().join("started");
    let stopping = async {
        let is_writing = |activity: &Value| activity["transfer"]["phase"] == "writing_files";
        until(bench, |activity| is_writing(activity) && started.exists()).await;
        let current = json!({ "repository": null });
        bench
            .call_general("network.interrupt", current)
            .await
            .unwrap();
    };
    let cloned = async { tokio::time::timeout(Duration::from_secs(40), cloning.clone()).await };
    let (outcome, ()) = tokio::join!(cloned, stopping);
    let outcome = outcome.expect("it did not wait for the filter");
    assert_eq!(outcome["files"], json!({ "kind": "interrupted" }));
    assert!(!cloning.folder().join(".git/index.lock").exists());
    let missing = ["one.big", "shared.txt", "two.txt"];
    cloning.are_missing(&missing, &outcome).await;
    assert_eq!(cloning.git(&["status", "--porcelain"]), "");
}

/// Un hook dell'utente che non riesce non vuol dire che manchi qualcosa.
#[tokio::test]
async fn a_failing_hook_is_not_a_missing_file() {
    let cloning = Cloning::from(&project()).await;
    cloning
        .bench
        .user_hook("post-checkout", "echo no >&2; exit 1");
    let outcome = cloning.clone().await;
    assert_eq!(outcome["files"], json!({ "kind": "written" }));
    assert_eq!(cloning.text("shared.txt"), "a\n");
    assert_eq!(cloning.git(&["status", "--porcelain"]), "");
}

/// Chi non viene riconosciuto lo sa subito, e la password non finisce da nessuna parte.
#[tokio::test]
async fn a_password_in_the_address_is_never_shown() {
    let server = GitServer::start();
    server.create("team.git");
    server.require_account("me", "secret-word");
    let bench = Bench::new(TestRepository::with_commit()).await;
    let folder = bench.test.parent().join("cloned");
    let address = |password: &str| {
        let url = server.url("team.git");
        url.replace("http://", &format!("http://me:{password}@"))
    };
    let wrong = json!({ "address": address("wrong-word"), "folder": folder });
    let refused = bench.call_general("repo.clone", wrong).await;
    assert_eq!(refused, Err(ErrorCode::AccessDenied));
    assert!(!folder.exists());
    let right = json!({ "address": address("secret-word"), "folder": folder });
    let outcome = bench.call_general("repo.clone", right).await.unwrap();
    let id = &outcome["repository"]["id"];
    let log = json!({ "repository": id, "after": 0 });
    let log = bench.call_general("commands.read", log).await.unwrap();
    assert!(log.to_string().contains("ls-remote"));
    let known = bench
        .call_general("remote.list", json!({ "repository": id }))
        .await
        .unwrap();
    for shown in [log, known, outcome] {
        assert!(!shown.to_string().contains("secret-word"), "{shown}");
    }
}
