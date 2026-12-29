//! Chi lavora con git su un progetto privato, e i suoi portachiavi.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use talea_app::{App, AppParts, FolderAccess, HostingServices, Settings, Vault};
use talea_core::ErrorCode;
use talea_git::SearchEnvironment;
use talea_testkit::{HostingKind, HostingServer, TestRepository};

/// Un progetto privato, e una Talea che ha già un account.
pub struct Team {
    app: App,
    pub service: HostingServer,
    pub address: String,
    pub test: TestRepository,
}

impl Team {
    pub async fn on(kind: HostingKind) -> Self {
        Self::at(HostingServer::start(kind)).await
    }

    pub async fn at(service: HostingServer) -> Self {
        let kind = service.kind();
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

    pub async fn call(&self, operation: &str, input: Value) -> Result<Value, ErrorCode> {
        let answer = self.app.call(operation, input).await;
        answer.map_err(|error| error.code)
    }

    pub async fn open(&self) -> Value {
        let input = json!({ "path": self.test.work_tree() });
        self.call("repo.open", input).await.unwrap()["id"].clone()
    }

    /// Pubblica il branch corrente nel progetto.
    pub async fn publish(&self, id: &Value) -> Result<Value, ErrorCode> {
        self.test.git(&["remote", "add", "origin", &self.address]);
        let input = json!({ "repository": id, "remote": "origin", "name": "main" });
        self.call("push.publish", input).await
    }

    /// Mette un portachiavi fra quelli dell'utente.
    pub fn use_keychain(&self, helper: &str) {
        let global = self.test.global_config();
        let global = global.to_str().unwrap();
        let configure = ["config", "--file", global, "credential.helper", helper];
        self.test.git(&configure);
    }

    /// Un portachiavi che scrive tutto in un file. Restituisce il file, con dentro queste password.
    pub fn use_plain_keychain(&self, known: &[&str]) -> PathBuf {
        let keychain = self.test.parent().join("keychain");
        let host = self.service.address().replace("http://", "");
        let lines = known.iter().map(|known| format!("http://{known}@{host}\n"));
        std::fs::write(&keychain, lines.collect::<String>()).unwrap();
        self.use_keychain(&format!("store --file={}", keychain.display()).replace('\\', "/"));
        keychain
    }

    /// Scarica, rifiutando di rispondere se viene chiesto qualcosa. Restituisce che cosa.
    pub async fn fetch_refusing(&self, id: &Value) -> (Value, Result<Value, ErrorCode>) {
        self.fetch_answering(id, json!({ "kind": "refused" })).await
    }

    /// Scarica, e risponde così a ciò che viene chiesto.
    pub async fn fetch_answering(
        &self,
        id: &Value,
        answer: Value,
    ) -> (Value, Result<Value, ErrorCode>) {
        let answering = async {
            for _ in 0..600 {
                let input = json!({ "repository": id });
                let activity = self.call("network.read", input).await.unwrap();
                let question = &activity["question"];
                if !question.is_null() {
                    let input =
                        json!({ "repository": id, "question": question["id"], "answer": answer });
                    self.call("network.answer", input).await.unwrap();
                    return question["about"].clone();
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            panic!("nothing was asked");
        };
        tokio::join!(answering, self.fetch(id, false))
    }

    pub async fn fetch(&self, id: &Value, is_automatic: bool) -> Result<Value, ErrorCode> {
        let input = json!({ "repository": id, "remote": null, "isAutomatic": is_automatic });
        self.call("remote.fetch", input).await
    }
}
