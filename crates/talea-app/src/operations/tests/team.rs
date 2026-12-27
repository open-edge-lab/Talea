//! Un repository condiviso con un collega, attraverso un server.

use serde_json::{Value, json};
use talea_testkit::{GitServer, TestRepository};

use super::bench::Bench;

/// L'utente lavora con Talea, il collega dal terminale.
pub struct Team {
    pub server: GitServer,
    pub bench: Bench,
    pub colleague: TestRepository,
}

impl Team {
    /// Entrambi partono da ciò che c'è in `main`.
    pub async fn sharing(test: TestRepository) -> Self {
        let server = GitServer::start();
        let url = server.create("team.git");
        test.git(&["remote", "add", "origin", &url]);
        test.git(&["push", "--quiet", "--set-upstream", "origin", "main"]);
        let colleague = TestRepository::unborn();
        colleague.git(&["remote", "add", "origin", &url]);
        colleague.git(&["fetch", "--quiet", "origin"]);
        colleague.git(&["switch", "--quiet", "main"]);
        Self {
            server,
            bench: Bench::new(test).await,
            colleague,
        }
    }

    /// Il collega cambia un file e lo invia.
    pub fn colleague_sends(&self, name: &str, content: &str) {
        self.colleague.write(name, content);
        self.colleague.commit(&format!("Change {name}"));
        self.colleague.git(&["push", "--quiet", "origin", "main"]);
    }

    pub async fn fetch(&self) -> Value {
        let input = json!({ "remote": null, "isAutomatic": false });
        self.bench.call("remote.fetch", input).await
    }

    /// Ciò che si sa del branch remoto.
    pub fn known(&self) -> String {
        let name = "refs/remotes/origin/main";
        self.bench.test.git(&["rev-parse", name])
    }
}
