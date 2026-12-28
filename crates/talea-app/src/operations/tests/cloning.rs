//! Un repository di un altro computer, in una cartella nuova. O arriva in fondo, o non resta nulla.

mod failures;

use std::path::PathBuf;

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{GitServer, TestRepository, write_script};

use super::bench::Bench;

/// Il server, e chi clona. Il repository aperto non c'entra: serve solo un motore.
struct Cloning {
    server: GitServer,
    bench: Bench,
}

impl Cloning {
    async fn from(source: &TestRepository) -> Self {
        let server = GitServer::start();
        let url = server.create("team.git");
        source.git(&["push", "--quiet", "--mirror", &url]);
        Self {
            server,
            bench: Bench::new(TestRepository::with_commit()).await,
        }
    }

    fn folder(&self) -> PathBuf {
        self.bench.test.parent().join("cloned")
    }

    fn input(&self) -> Value {
        json!({ "address": self.server.url("team.git"), "folder": self.folder() })
    }

    async fn try_clone(&self) -> Result<Value, ErrorCode> {
        self.bench.call_general("repo.clone", self.input()).await
    }

    async fn clone(&self) -> Value {
        self.try_clone().await.unwrap()
    }

    /// Risposta di git nella cartella nuova.
    fn git(&self, arguments: &[&str]) -> String {
        let folder = self.folder();
        let inside = ["-C", folder.to_str().unwrap()];
        self.bench.test.git(&[&inside, arguments].concat())
    }

    fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.folder().join(name)).unwrap()
    }
}

/// Due branch, un tag con un messaggio su un commit che non è in nessuno dei due, e uno senza.
fn project() -> TestRepository {
    let source = TestRepository::with_commit();
    source.write("shared.txt", "a\n");
    source.commit("Second");
    source.git(&["switch", "--quiet", "--create", "develop"]);
    source.write("develop.txt", "develop\n");
    source.commit("Develop");
    source.git(&["switch", "--quiet", "--detach"]);
    source.write("old.txt", "old\n");
    source.commit("Old");
    source.git(&["tag", "--annotate", "--message=Out", "v0"]);
    source.git(&["switch", "--quiet", "main"]);
    source.git(&["tag", "v1"]);
    source
}

/// Come dopo `git clone`: chi continua dal terminale non deve accorgersi della differenza.
#[tokio::test]
async fn a_clone_is_like_the_one_git_makes() {
    let source = project();
    let cloning = Cloning::from(&source).await;
    let url = cloning.server.url("team.git");
    let outcome = cloning.clone().await;
    assert_eq!(outcome["files"]["kind"], "written");
    assert_eq!(outcome["repository"]["name"], "cloned");
    assert_eq!(cloning.text("shared.txt"), "a\n");

    let parent = cloning.bench.test.parent();
    let other = parent.join("by git");
    let clone = ["clone", "--quiet", &url, other.to_str().unwrap()];
    cloning.bench.test.git(&clone);
    let by_git = |arguments: &[&str]| {
        let inside = ["-C", other.to_str().unwrap()];
        cloning.bench.test.git(&[&inside, arguments].concat())
    };
    for arguments in [
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname) %(symref) %(upstream)",
        ][..],
        &["config", "--local", "--get-regexp", "^(remote|branch)\\."],
        &["status", "--porcelain", "--branch"],
        &["symbolic-ref", "HEAD"],
    ] {
        assert_eq!(cloning.git(arguments), by_git(arguments), "{arguments:?}");
    }

    // È già aperto, e Talea sa che l'utente usa quel remoto.
    let id = &outcome["repository"]["id"];
    let call = async |operation: &str, input: Value| {
        let answer = cloning.bench.call_general(operation, input).await;
        answer.unwrap_or_else(|code| panic!("{operation}: {code:?}"))
    };
    let status = call("repo.status", json!({ "repository": id })).await;
    assert_eq!(status["head"]["name"], "main");
    let fetch = json!({ "repository": id, "remote": null, "isAutomatic": true });
    assert_eq!(call("remote.fetch", fetch).await, "done");
    let recent = call("repo.recent", json!({})).await;
    assert_eq!(recent[0]["name"], "cloned", "{recent}");
}

/// Il branch principale lo decide il remoto, non chi clona.
#[tokio::test]
async fn work_starts_from_the_main_branch_of_the_remote() {
    let cloning = Cloning::from(&project()).await;
    let head = ["symbolic-ref", "HEAD", "refs/heads/develop"];
    cloning.server.git("team.git", &head);
    cloning.clone().await;
    assert_eq!(cloning.git(&["branch", "--show-current"]), "develop");
    assert_eq!(cloning.text("develop.txt"), "develop\n");

    // Un commit senza branch, e un branch che non c'è.
    for (value, expected) in [
        ("refs/tags/v0^{commit}", "old.txt"),
        ("refs/heads/gone", ""),
    ] {
        let cloning = Cloning::from(&project()).await;
        if expected.is_empty() {
            let head = ["symbolic-ref", "HEAD", value];
            cloning.server.git("team.git", &head);
        } else {
            let commit = cloning.server.git("team.git", &["rev-parse", value]);
            let head = ["update-ref", "--no-deref", "HEAD", commit.trim()];
            cloning.server.git("team.git", &head);
        }
        let outcome = cloning.clone().await;
        assert_eq!(outcome["files"]["kind"], "written");
        assert_eq!(
            cloning.folder().join("old.txt").exists(),
            !expected.is_empty()
        );
        let branches = cloning.git(&["for-each-ref", "refs/remotes"]);
        assert!(branches.contains("refs/remotes/origin/develop"));
    }
}

/// Un progetto appena creato su GitHub: ci si mette il primo commit e lo si invia, senza dover decidere altro.
#[tokio::test]
async fn an_empty_repository_is_ready_for_the_first_commit() {
    let server = GitServer::start();
    let url = server.create("team.git");
    let bench = Bench::new(TestRepository::with_commit()).await;
    let folder = bench.test.parent().join("cloned");
    let input = json!({ "address": url, "folder": folder });
    let outcome = bench.call_general("repo.clone", input).await.unwrap();
    let id = &outcome["repository"]["id"];
    std::fs::write(folder.join("README.md"), "first\n").unwrap();
    let commit = json!({ "repository": id, "message": "First", "files": ["README.md"] });
    let commit = bench.call_general("commit.create", commit).await.unwrap();
    assert_eq!(commit["kind"], "created");
    let push = json!({ "repository": id, "withTags": false });
    let push = bench.call_general("push.branch", push).await.unwrap();
    assert_eq!(push["kind"], "done", "{push}");
    let sent = server.git("team.git", &["log", "--format=%s", "HEAD"]);
    assert_eq!(sent.trim(), "First");
    let followed = bench.test.git(&[
        "-C",
        folder.to_str().unwrap(),
        "rev-parse",
        "--abbrev-ref",
        "main@{upstream}",
    ]);
    assert_eq!(followed, "origin/main");
}

/// Git non mescola i due modi di identificare gli oggetti, e quale usi di solito dipende dalla versione.
#[tokio::test]
async fn the_remote_decides_how_objects_are_identified() {
    let server = GitServer::start();
    let url = server.create_with("team.git", "sha256");
    let bench = Bench::new(TestRepository::with_commit()).await;
    let folder = bench.test.parent().join("source");
    let source = folder.to_str().unwrap();
    let git = |arguments: &[&str]| bench.test.git(&[&["-C", source], arguments].concat());
    let init = [
        "init",
        "--quiet",
        "--object-format=sha256",
        "--initial-branch=main",
    ];
    bench.test.git(&[&init[..], &[source]].concat());
    std::fs::write(folder.join("a.txt"), "a\n").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "--quiet", "--message=First"]);
    git(&["push", "--quiet", &url, "main"]);
    let cloned = bench.test.parent().join("cloned");
    let input = json!({ "address": url, "folder": cloned });
    let outcome = bench.call_general("repo.clone", input).await.unwrap();
    assert_eq!(outcome["files"]["kind"], "written");
    let text = std::fs::read_to_string(cloned.join("a.txt"));
    assert_eq!(text.unwrap(), "a\n");
}

/// Chi ha un modello per i repository nuovi, per esempio con un hook che cerca le password, lo vuole anche qui: e sono
/// programmi suoi, non del remoto.
#[tokio::test]
async fn programs_of_the_user_need_no_question() {
    let cloning = Cloning::from(&project()).await;
    let test = &cloning.bench.test;
    let template = test.parent().join("template");
    write_script(&template.join("hooks/pre-commit"), "touch ../checked");
    let global = test.global_config();
    let (global, template) = (global.to_str().unwrap(), template.to_str().unwrap());
    let set = |key: &str, value: &str| test.git(&["config", "--file", global, key, value]);
    set("init.templateDir", template);
    set("clone.defaultRemoteName", "upstream");
    let outcome = cloning.clone().await;
    assert_eq!(cloning.git(&["remote"]), "upstream");
    let id = &outcome["repository"]["id"];
    std::fs::write(cloning.folder().join("shared.txt"), "mine\n").unwrap();
    let commit = json!({ "repository": id, "message": "Mine", "files": ["shared.txt"] });
    let commit = cloning.bench.call_general("commit.create", commit).await;
    assert_eq!(commit.unwrap()["kind"], "created");
    assert!(cloning.bench.test.parent().join("checked").exists());
}

/// Con `core.hooksPath = .githooks` fra le impostazioni dell'utente, gli hook li porta il repository.
#[tokio::test]
async fn hooks_that_arrive_do_not_start() {
    let source = project();
    let hook = source.work_tree().join(".githooks/post-checkout");
    write_script(&hook, "touch ../started");
    source.git(&["add", "--all"]);
    source.git(&["update-index", "--chmod=+x", ".githooks/post-checkout"]);
    source.commit("Hooks");
    let cloning = Cloning::from(&source).await;
    let global = cloning.bench.test.global_config();
    let set = [
        "config",
        "--file",
        global.to_str().unwrap(),
        "core.hooksPath",
        ".githooks",
    ];
    cloning.bench.test.git(&set);
    let outcome = cloning.clone().await;
    assert!(cloning.folder().join(".githooks/post-checkout").exists());
    assert!(!cloning.bench.test.parent().join("started").exists());
    // Per tutto il resto prima li si deve vedere.
    let id = &outcome["repository"]["id"];
    let stage = json!({ "repository": id, "message": "Mine", "files": ["shared.txt"] });
    std::fs::write(cloning.folder().join("shared.txt"), "mine\n").unwrap();
    let refused = cloning.bench.call_general("commit.create", stage).await;
    assert_eq!(refused, Err(ErrorCode::ProgramsNotTrusted));
}
