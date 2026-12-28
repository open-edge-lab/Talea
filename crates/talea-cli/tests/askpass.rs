//! Git chiede nome e password avviando l'eseguibile di Talea, che consegna la domanda al motore e la risposta a git.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use talea_app::{App, AppParts, FolderAccess, Settings};
use talea_core::ErrorCode;
use talea_git::SearchEnvironment;
use talea_testkit::{GitServer, Mischief, TestRepository};

const USER: &str = "giulia";
const PASSWORD: &str = "open sesame: \"però\" 🌱";

struct Protected {
    app: App,
    id: Value,
    test: TestRepository,
    server: GitServer,
}

impl Protected {
    /// Un repository il cui server vuole sapere chi si collega.
    async fn new() -> Self {
        let server = GitServer::start();
        let url = server.create("team.git");
        let test = TestRepository::with_commit();
        test.git(&["remote", "add", "origin", &url]);
        test.git(&["push", "--quiet", "--set-upstream", "origin", "main"]);
        server.require_account(USER, PASSWORD);
        let parts = AppParts::of_this_computer(FolderAccess::Everywhere, Settings::forgetful());
        let app = App::new(AppParts {
            search: SearchEnvironment {
                variables: test.variables(),
                ..SearchEnvironment::from_process()
            },
            askpass: Some(PathBuf::from(env!("CARGO_BIN_EXE_talea"))),
            ..parts
        });
        let opened = app.call("repo.open", json!({ "path": test.work_tree() }));
        let id = opened.await.unwrap()["id"].clone();
        Self {
            app,
            id,
            test,
            server,
        }
    }

    /// Senza qualcosa di nuovo da scaricare, git si ferma all'elenco dei branch.
    fn a_colleague_sends_a_commit(&self) {
        let identity = [
            "-c",
            "user.name=Bruno",
            "-c",
            "user.email=bruno@example.com",
        ];
        let run = |arguments: &[&str]| {
            let arguments = [&identity[..], arguments].concat();
            self.server.git("team.git", &arguments)
        };
        let commit = run(&["commit-tree", "main^{tree}", "-p", "main", "-m", "Theirs"]);
        run(&["update-ref", "refs/heads/main", &commit]);
    }

    async fn fetch(&self) -> Result<Value, ErrorCode> {
        let input = json!({ "repository": self.id, "remote": null, "isAutomatic": false });
        let answer = self.app.call("remote.fetch", input).await;
        answer.map_err(|error| error.code)
    }

    /// Aspetta la prossima domanda.
    async fn question(&self) -> Value {
        for _ in 0..600 {
            let input = json!({ "repository": self.id });
            let activity = self.app.call("network.read", input).await.unwrap();
            if !activity["question"].is_null() {
                return activity["question"].clone();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("nothing was asked");
    }

    /// Scarica, rispondendo a una domanda sola.
    async fn fetch_answering(&self, answer: Value) -> (Value, Result<Value, ErrorCode>) {
        let answering = async {
            let question = self.question().await;
            let id = &question["id"];
            let input = json!({ "repository": self.id, "question": id, "answer": answer });
            let is_taken = self.app.call("network.answer", input).await.unwrap();
            assert_eq!(is_taken, true);
            question["about"].clone()
        };
        tokio::join!(answering, self.fetch())
    }
}

fn account(password: &str, is_kept: bool) -> Value {
    json!({ "kind": "account", "user": USER, "password": password, "isKept": is_kept })
}

/// File in cui è scritto un testo.
fn files_with(folder: &Path, text: &str) -> Vec<PathBuf> {
    let mut folders = vec![folder.to_owned()];
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in folder.read_dir().unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains(text) {
                found.push(path);
            }
        }
    }
    found
}

#[tokio::test]
async fn an_account_is_asked_once_and_never_written_down() {
    let protected = Protected::new().await;
    let (asked, outcome) = protected.fetch_answering(account(PASSWORD, true)).await;
    assert_eq!(outcome, Ok(json!("done")));
    let server = protected.server.url("").replace("http://", "");
    let server = server.trim_end_matches('/');
    let expected = json!({
        "kind": "account",
        "server": server,
        "user": null,
        "canBeKept": false,
        "isExposed": false,
    });
    assert_eq!(asked, expected);
    // Talea lo ricorda finché resta aperta, anche per ciò che parte da solo.
    assert_eq!(protected.fetch().await, Ok(json!("done")));
    let input = json!({ "repository": protected.id, "remote": null, "isAutomatic": true });
    let checked = protected.app.call("remote.fetch", input).await;
    assert_eq!(checked.unwrap(), "done");

    let input = json!({ "repository": protected.id, "after": 0 });
    let log = protected.app.call("commands.read", input).await.unwrap();
    assert!(!log.to_string().contains("sesame"), "{log}");
    let written = files_with(protected.test.parent(), "sesame");
    assert_eq!(written, Vec::<PathBuf>::new());
}

#[tokio::test]
async fn a_wrong_password_is_forgotten() {
    let protected = Protected::new().await;
    let (_, outcome) = protected.fetch_answering(account("wrong", true)).await;
    assert_eq!(outcome, Err(ErrorCode::AccessDenied));
    let refusal = json!({ "kind": "refused" });
    let (asked, outcome) = protected.fetch_answering(refusal).await;
    assert_eq!(asked["kind"], "account", "it must ask again");
    assert_eq!(outcome, Err(ErrorCode::AccessDenied));
    let (_, outcome) = protected.fetch_answering(account(PASSWORD, false)).await;
    assert_eq!(outcome, Ok(json!("done")));
    // Non andava ricordata: la volta dopo la chiede di nuovo.
    let (_, outcome) = protected.fetch_answering(account(PASSWORD, false)).await;
    assert_eq!(outcome, Ok(json!("done")));
}

/// Con un portachiavi è git a conservarla, e Talea a toglierla se l'utente non vuole.
#[tokio::test]
async fn the_keychain_keeps_only_what_the_user_wants() {
    let protected = Protected::new().await;
    let keychain = protected.test.parent().join("keychain");
    let helper = format!("store --file={}", keychain.display()).replace('\\', "/");
    let global = protected.test.global_config();
    let global = global.to_str().unwrap();
    let configure = ["config", "--file", global, "credential.helper", &helper];
    protected.test.git(&configure);
    let is_kept = || std::fs::read_to_string(&keychain).is_ok_and(|kept| kept.contains(USER));

    // Il server lo riconosce, e poi cade: git lo ha già messo nel portachiavi.
    protected.a_colleague_sends_a_commit();
    protected.server.misbehave(Mischief::FallsAfter(60));
    let (_, outcome) = protected.fetch_answering(account(PASSWORD, false)).await;
    assert_eq!(outcome, Err(ErrorCode::RemoteUnreachable));
    assert!(!is_kept());
    protected.server.misbehave(Mischief::None);

    let (asked, outcome) = protected.fetch_answering(account(PASSWORD, false)).await;
    assert_eq!(asked["canBeKept"], true);
    assert_eq!(outcome, Ok(json!("done")));
    assert!(!is_kept());

    let (_, outcome) = protected.fetch_answering(account(PASSWORD, true)).await;
    assert_eq!(outcome, Ok(json!("done")));
    assert!(is_kept());
    assert_eq!(protected.fetch().await, Ok(json!("done")));
}

/// Una password scritta nell'indirizzo vale come risposta alla domanda, e non finisce da nessuna parte.
#[tokio::test]
async fn a_password_in_an_address_answers_the_question() {
    let protected = Protected::new().await;
    let real = protected.server.url("team.git");
    let encoded = PASSWORD.bytes().map(|byte| format!("%{byte:02X}"));
    let encoded = encoded.collect::<Vec<_>>().concat();
    let address = real.replace("http://", &format!("http://{USER}:{encoded}@"));
    let change = json!({ "repository": protected.id, "name": "origin", "address": address });
    let changed = protected.app.call("remote.change_url", change).await;
    changed.unwrap();
    let written = protected.test.git(&["config", "remote.origin.url"]);
    assert_eq!(written, real.replace("http://", &format!("http://{USER}@")));
    protected.a_colleague_sends_a_commit();
    assert_eq!(protected.fetch().await, Ok(json!("done")));
    for text in ["sesame", &encoded] {
        let written = files_with(protected.test.parent(), text);
        assert_eq!(written, Vec::<PathBuf>::new());
    }
}

/// Chi ha scritto l'indirizzo vuole far credere che il server sia un altro.
#[tokio::test]
async fn the_question_names_the_server_that_receives_the_answer() {
    let protected = Protected::new().await;
    let address = protected.server.url("team.git");
    let real = address.trim_start_matches("http://");
    let deceptive = format!("http://github.com%2Fteam%27@{real}");
    protected
        .test
        .git(&["remote", "set-url", "origin", &deceptive]);
    let refusal = json!({ "kind": "refused" });
    let (asked, outcome) = protected.fetch_answering(refusal).await;
    assert_eq!(asked["server"], real.trim_end_matches("/team.git"));
    assert_eq!(asked["user"], "github.com/team'");
    assert_eq!(outcome, Err(ErrorCode::AccessDenied));
}

/// Ciò che parte da solo non apre finestre e non fa domande.
#[tokio::test]
async fn nothing_is_asked_by_an_automatic_fetch() {
    let protected = Protected::new().await;
    let (_, outcome) = protected.fetch_answering(account(PASSWORD, false)).await;
    assert_eq!(outcome, Ok(json!("done")));
    let input = json!({ "repository": protected.id, "remote": null, "isAutomatic": true });
    let refused = protected.app.call("remote.fetch", input).await.unwrap_err();
    assert_eq!(refused.code, ErrorCode::AccessDenied);
}

/// Un hook può avviare `talea` per i fatti suoi: eredita le stesse variabili, ma non sta facendo una domanda.
#[test]
fn commands_are_not_mistaken_for_questions() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_talea"))
        .arg("--version")
        .env("TALEA_ASKPASS_CHANNEL", "nowhere")
        .env("TALEA_ASKPASS_SECRET", "guessed")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("talea "));
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_talea"))
        .arg("Enter passphrase for key '/home/me/.ssh/id': ")
        .env("TALEA_ASKPASS_CHANNEL", "nowhere")
        .env("TALEA_ASKPASS_SECRET", "guessed")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(output.stdout, b"");
}
