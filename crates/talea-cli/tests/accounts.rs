//! Git si fa riconoscere con l'account collegato, senza che nessuno chieda una password e senza lasciarla in giro.

// Anche le funzioni di appoggio fanno parte del test: se falliscono deve fallire.
#![allow(clippy::panic, clippy::unwrap_used)]

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use talea_app::{App, AppParts, FolderAccess, HostingServices, Settings, Vault};
use talea_core::ErrorCode;
use talea_git::SearchEnvironment;
use talea_testkit::{HostingKind, HostingServer, TestRepository};

/// Un progetto privato, e una Talea che ha già un account.
struct Team {
    app: App,
    service: HostingServer,
    address: String,
    test: TestRepository,
}

impl Team {
    async fn on(kind: HostingKind) -> Self {
        let service = HostingServer::start(kind);
        let other = HostingServer::start(kind);
        service.add_person("giulia", "Giulia Ferri");
        let address = service.add_project("team/app", true);
        let services = match kind {
            HostingKind::GitHub => (service.address(), other.address()),
            HostingKind::GitLab => (other.address(), service.address()),
        };
        let test = TestRepository::with_commit();
        let parts = AppParts::of_this_computer(FolderAccess::Everywhere, Settings::forgetful());
        let app = App::new(AppParts {
            search: SearchEnvironment {
                variables: test.variables(),
                ..SearchEnvironment::from_process()
            },
            services: HostingServices::at(services).unwrap(),
            vault: Vault::forgetful(),
            askpass: Some(PathBuf::from(env!("CARGO_BIN_EXE_talea"))),
            ..parts
        });
        let team = Self {
            app,
            service,
            address,
            test,
        };
        team.sign_in(kind).await;
        team
    }

    async fn sign_in(&self, kind: HostingKind) {
        let service = match kind {
            HostingKind::GitHub => "github",
            HostingKind::GitLab => "gitlab",
        };
        let offer = self.call("account.connect", json!({ "service": service }));
        let code = offer.await.unwrap()["code"].clone();
        self.service.confirm(code.as_str().unwrap(), "giulia");
        let answer = self.call("account.await", json!({ "code": code }));
        assert_eq!(answer.await.unwrap()["kind"], "connected");
    }

    async fn call(&self, operation: &str, input: Value) -> Result<Value, ErrorCode> {
        let answer = self.app.call(operation, input).await;
        answer.map_err(|error| error.code)
    }

    async fn open(&self) -> Value {
        let input = json!({ "path": self.test.work_tree() });
        self.call("repo.open", input).await.unwrap()["id"].clone()
    }

    /// Pubblica il branch corrente nel progetto.
    async fn publish(&self, id: &Value) -> Result<Value, ErrorCode> {
        self.test.git(&["remote", "add", "origin", &self.address]);
        let input = json!({ "repository": id, "remote": "origin", "name": "main" });
        self.call("push.publish", input).await
    }

    /// Scarica, rifiutando di rispondere se viene chiesto qualcosa. Restituisce che cosa.
    async fn fetch_refusing(&self, id: &Value) -> (Value, Result<Value, ErrorCode>) {
        let refusing = async {
            for _ in 0..600 {
                let input = json!({ "repository": id });
                let activity = self.call("network.read", input).await.unwrap();
                let question = &activity["question"];
                if !question.is_null() {
                    let refusal = json!({ "kind": "refused" });
                    let input =
                        json!({ "repository": id, "question": question["id"], "answer": refusal });
                    self.call("network.answer", input).await.unwrap();
                    return question["about"].clone();
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            panic!("nothing was asked");
        };
        tokio::join!(refusing, self.fetch(id, false))
    }

    async fn fetch(&self, id: &Value, is_automatic: bool) -> Result<Value, ErrorCode> {
        let input = json!({ "repository": id, "remote": null, "isAutomatic": is_automatic });
        self.call("remote.fetch", input).await
    }
}

const BOTH: [HostingKind; 2] = [HostingKind::GitHub, HostingKind::GitLab];

#[tokio::test]
async fn a_private_project_needs_no_password() {
    for kind in BOTH {
        let team = Team::on(kind).await;
        let id = team.open().await;
        let sent = team.publish(&id).await.unwrap();
        assert_eq!(sent["kind"], "done", "{sent}");
        assert_eq!(team.fetch(&id, false).await, Ok(json!("done")));
        // Anche ciò che parte da solo.
        assert_eq!(team.fetch(&id, true).await, Ok(json!("done")));

        let folder = team.test.parent().join("again");
        let input = json!({ "address": team.address, "folder": folder });
        let cloned = team.call("repo.clone", input).await.unwrap();
        assert_eq!(cloned["files"]["kind"], "written", "{cloned}");
        assert_eq!(
            team.test
                .git(&["-C", "../again", "config", "remote.origin.url"]),
            team.address
        );
    }
}

/// Un token dura poco: nel portachiavi di git, scaduto, farebbe fallire i comandi dal terminale.
#[tokio::test]
async fn the_access_never_enters_the_keychain_of_git() {
    for kind in BOTH {
        let team = Team::on(kind).await;
        let keychain = team.test.parent().join("keychain");
        let helper = format!("store --file={}", keychain.display()).replace('\\', "/");
        let global = team.test.global_config();
        let global = global.to_str().unwrap();
        let configure = ["config", "--file", global, "credential.helper", &helper];
        team.test.git(&configure);
        let id = team.open().await;
        assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
        assert_eq!(team.fetch(&id, false).await, Ok(json!("done")));
        let kept = std::fs::read_to_string(&keychain).unwrap_or_default();
        assert!(!kept.contains("access-"), "{kept}");
    }
}

/// Chi usa già un altro portachiavi non nota differenze: risponde lui.
#[tokio::test]
async fn the_keychain_of_git_answers_first() {
    let team = Team::on(HostingKind::GitHub).await;
    let personal = team.service.give_personal_token("giulia");
    let keychain = team.test.parent().join("keychain");
    let host = team.service.address().replace("http://", "");
    std::fs::write(&keychain, format!("http://giulia:{personal}@{host}\n")).unwrap();
    let helper = format!("store --file={}", keychain.display()).replace('\\', "/");
    let global = team.test.global_config();
    let configure = ["config", "--file", global.to_str().unwrap()];
    let configure = [&configure[..], &["credential.helper", &helper]].concat();
    team.test.git(&configure);
    let id = team.open().await;
    // L'account collegato non vale più: se servisse, non si arriverebbe in fondo.
    team.service.expire_tokens();
    let personal = team.service.give_personal_token("giulia");
    std::fs::write(&keychain, format!("http://giulia:{personal}@{host}\n")).unwrap();
    assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
    let kept = std::fs::read_to_string(&keychain).unwrap();
    assert!(kept.contains(&personal), "it was not Talea's to remove");
}

/// Chi scrive un altro nome nell'indirizzo vuole un altro account.
#[tokio::test]
async fn another_name_in_the_address_is_another_account() {
    let team = Team::on(HostingKind::GitHub).await;
    let id = team.open().await;
    assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
    let other = team.address.replace("http://", "http://bruno@");
    team.test.git(&["remote", "set-url", "origin", &other]);
    let (asked, outcome) = team.fetch_refusing(&id).await;
    assert_eq!(asked["user"], "bruno");
    assert_eq!(outcome, Err(ErrorCode::AccessDenied));
    let own = team.address.replace("http://", "http://Giulia@");
    team.test.git(&["remote", "set-url", "origin", &own]);
    assert_eq!(team.fetch(&id, false).await, Ok(json!("done")));
}

/// Se il server non accetta più il permesso, la volta dopo Talea lo rinnova. Se non può, chiede all'utente.
#[tokio::test]
async fn a_refused_access_is_renewed_or_asked_for() {
    let team = Team::on(HostingKind::GitLab).await;
    let id = team.open().await;
    assert_eq!(team.publish(&id).await.unwrap()["kind"], "done");
    team.service.expire_tokens();
    let refused = team.fetch(&id, false).await;
    assert_eq!(refused, Err(ErrorCode::AccessDenied));
    assert_eq!(team.fetch(&id, false).await, Ok(json!("done")));

    team.service.forget_everyone();
    let refused = team.fetch(&id, false).await;
    assert_eq!(refused, Err(ErrorCode::AccessDenied));
    let accounts = team.call("account.list", json!({})).await.unwrap();
    assert_eq!(accounts[0]["state"], "not_accepted");
    let (asked, outcome) = team.fetch_refusing(&id).await;
    assert_eq!(asked["kind"], "account");
    assert_eq!(outcome, Err(ErrorCode::AccessDenied));
}
