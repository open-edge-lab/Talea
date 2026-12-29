//! Un repository collegato a un progetto di un servizio finto.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::{HostingKind, HostingServer, TestRepository, TestRequest};

use super::bench::Bench;
use crate::HostingServices;

/// Un progetto con un collega, Bruno, e il computer di Giulia.
pub struct Team {
    pub server: HostingServer,
    pub bench: Bench,
    /// Pagine aperte nel browser.
    pub opened: Arc<Mutex<Vec<String>>>,
}

impl Team {
    /// `team/app` ha `main` e `topic`, e Giulia ne ha una copia in cui non ha ancora fatto nulla.
    pub async fn new(kind: HostingKind) -> Self {
        Self::with(kind, |_| {}).await
    }

    pub async fn with(kind: HostingKind, prepare: impl FnOnce(&HostingServer)) -> Self {
        let server = HostingServer::start(kind);
        server.add_person("giulia", "Giulia Ferri");
        server.add_person("bruno", "Bruno Conti");
        let address = server.add_project("team/app", false);
        server.commit("team/app", "main", "app.txt", "first\n");
        server.commit("team/app", "topic", "topic.txt", "topic\n");
        prepare(&server);
        let test = TestRepository::unborn();
        test.git(&["remote", "add", "origin", &address]);
        test.git(&["fetch", "--quiet", "origin"]);
        test.git(&["reset", "--quiet", "--hard", "origin/main"]);
        // Un altro servizio, che qui non c'entra.
        let other = "http://127.0.0.1:9";
        let services = match kind {
            HostingKind::GitHub => (server.address(), other),
            HostingKind::GitLab => (other, server.address()),
        };
        let services = HostingServices::at(services).unwrap();
        let opened = Arc::default();
        let bench = Bench::with_services(test, services, Arc::clone(&opened)).await;
        Self {
            server,
            bench,
            opened,
        }
    }

    pub async fn connect(&self) {
        let service = match self.server.kind() {
            HostingKind::GitHub => "github",
            HostingKind::GitLab => "gitlab",
        };
        let token = self.server.give_personal_token("giulia");
        let account = json!({
            "service": service, "server": self.server.address(), "token": token,
        });
        let connecting = self
            .bench
            .call_general("account.connect_with_token", account);
        connecting.await.unwrap();
    }

    pub fn place(&self, project: &str) -> Value {
        json!({ "server": self.server.address(), "project": project })
    }

    pub async fn list(&self) -> Value {
        self.bench.call("change_request.list", json!({})).await
    }

    pub async fn read(&self, project: &str, number: u32) -> Value {
        let input = json!({ "place": self.place(project), "number": number });
        self.bench.call("change_request.read", input).await
    }

    /// Prova una richiesta com'è adesso.
    pub async fn check_out(&self, number: u32, local_changes: &str) -> Value {
        let read = self.read("team/app", number).await;
        let head = &read["request"]["summary"]["head"];
        let tried = self.check_out_at(number, head, local_changes).await;
        let tried = tried.unwrap();
        let outcome = tried["outcome"].clone();
        if ["done", "unchanged"]
            .map(Value::from)
            .contains(&outcome["kind"])
        {
            assert_eq!(tried["branch"], self.branch());
        }
        outcome
    }

    /// Come [`Self::check_out`], per chi l'ha guardata quando il suo ultimo commit era questo.
    pub async fn check_out_at(
        &self,
        number: u32,
        head: &Value,
        local_changes: &str,
    ) -> Result<Value, ErrorCode> {
        let input = json!({
            "place": self.place("team/app"), "number": number, "head": head,
            "localChanges": local_changes,
        });
        self.bench.try_call("change_request.check_out", input).await
    }

    /// Bruno propone un commit dalla sua copia, che il repository di Giulia non conosce.
    pub fn propose_from_fork(&self, number: u32) -> String {
        self.server.fork("team/app", "bruno/app");
        let commit = self.server.commit("bruno/app", "fix", "fix.txt", "fix\n");
        self.server.add_request(TestRequest {
            number,
            author: "bruno".to_owned(),
            branch: "fix".to_owned(),
            fork: Some("bruno/app".to_owned()),
            ..TestRequest::default()
        });
        commit
    }

    pub fn git(&self, arguments: &[&str]) -> String {
        self.bench.test.git(arguments)
    }

    pub fn branch(&self) -> String {
        self.git(&["branch", "--show-current"])
    }

    pub fn tip(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }
}
