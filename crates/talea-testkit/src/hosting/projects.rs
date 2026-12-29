//! I progetti di un servizio finto. Ognuno ha un repository vero, che si clona dallo stesso indirizzo.

use serde_json::{Value, json};

use super::{HostingServer, Site};
use crate::git_server::GitServer;
use crate::http::Request;

#[derive(Debug, Clone)]
pub struct TestProject {
    /// Come `team/app`.
    pub path: String,
    /// Un progetto privato risponde solo a chi si fa riconoscere.
    pub is_private: bool,
    pub description: Option<String>,
}

/// Quanti progetti stanno in una parte dell'elenco. Quelli veri ne mettono cento.
const PAGE: usize = 3;

impl Site {
    /// Una parte dell'elenco, come la scrivono tutti e due i servizi.
    pub(super) fn page_of_projects(
        &self,
        after: Option<&str>,
        describe: impl Fn(&TestProject) -> Value,
    ) -> Value {
        let start = after.map_or(0, |after| after.parse().expect("a cursor of this server"));
        let end = self.projects.len().min(start + PAGE);
        let nodes = self.projects[start..end].iter().map(describe);
        json!({
            "nodes": nodes.collect::<Vec<_>>(),
            "pageInfo": { "hasNextPage": end < self.projects.len(), "endCursor": end.to_string() },
        })
    }

    pub(super) fn knows(&self, project: &str) -> bool {
        self.projects.iter().any(|known| known.path == project)
    }

    /// Vero se chi parla con git può usare un progetto.
    pub(super) fn lets_git_in(&self, request: &Request) -> bool {
        let is_about = |project: &&TestProject| {
            let start = format!("/{}.git/", project.path);
            request.path.starts_with(&start)
        };
        let project = self.projects.iter().find(is_about);
        // Per inviare bisogna sempre farsi riconoscere.
        let is_open = project.is_some_and(|project| !project.is_private);
        if is_open && !request.path.contains("git-receive-pack") {
            return true;
        }
        // Come i servizi veri, che insieme a un token accettano qualsiasi nome.
        let password = request.password();
        password.is_some_and(|password| self.accesses.login_of(&password).is_some())
    }
}

impl HostingServer {
    /// Crea un progetto con un repository vuoto, e ne restituisce l'indirizzo.
    pub fn add_project(&self, path: &str, is_private: bool) -> String {
        self.git.create(&format!("{path}.git"));
        self.site().projects.push(TestProject {
            path: path.to_owned(),
            is_private,
            description: is_private.then(|| "Only for us".to_owned()),
        });
        format!("{}/{path}.git", self.address)
    }

    /// Il proprietario lo elimina. I commit delle richieste già aperte restano.
    pub fn remove_project(&self, path: &str) {
        self.site().projects.retain(|project| project.path != path);
    }

    /// Un progetto con un nome che un servizio vero non accetterebbe, e senza repository.
    pub fn add_project_named_by_hand(&self, path: &str) {
        self.site().projects.push(TestProject {
            path: path.to_owned(),
            is_private: false,
            description: None,
        });
    }

    /// Server da cui git riceve, e a cui invia. Per guardarci dentro, o farlo comportare male.
    pub fn git(&self) -> &GitServer {
        &self.git
    }
}
