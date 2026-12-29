//! I progetti di un servizio finto. Ognuno ha un repository vero, che si clona dallo stesso indirizzo.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::graphql::Asked;
use super::people::TestPerson;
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
    /// Progetto da cui nasce, se è un fork.
    pub parent: Option<String>,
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

    pub(super) fn parent_of(&self, project: &str) -> Option<&str> {
        let known = self.projects.iter().find(|known| known.path == project)?;
        known.parent.as_deref()
    }

    pub(super) fn branches_of(&self, project: &str) -> Vec<String> {
        if !self.knows(project) {
            return Vec::new();
        }
        let arguments = ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"];
        let names = self.git.git(&format!("{project}.git"), &arguments);
        names.lines().map(str::to_owned).collect()
    }

    /// Chi ha scritto i commit chiesti, con il nome che ognuno ha nella domanda: vuoto per quelli che il progetto non
    /// ha. `describe` riceve l'autore, se è iscritto.
    pub(super) fn authors(
        &self,
        project: &str,
        asked: &Asked,
        describe: impl Fn(Option<&TestPerson>) -> Value,
    ) -> Option<Map<String, Value>> {
        if !self.knows(project) {
            return None;
        }
        let arguments = ["log", "--all", "--format=%H %ae"];
        let known = self.git.git(&format!("{project}.git"), &arguments);
        let emails: HashMap<&str, &str> = known
            .lines()
            .filter_map(|line| line.split_once(' '))
            .collect();
        let commits = asked.texts_named("c").into_iter().map(|(name, commit)| {
            let email = emails.get(commit.as_str());
            let author = email.map(|email| describe(self.people.with_email(email)));
            (name, author.unwrap_or_default())
        });
        Some(commits.collect())
    }

    /// Ultimo commit di un branch.
    pub(super) fn tip(&self, project: &str, branch: &str) -> Option<String> {
        let name = format!("refs/heads/{branch}");
        let arguments = ["for-each-ref", "--format=%(objectname)", &name];
        let found = self.git.git(&format!("{project}.git"), &arguments);
        (!found.is_empty()).then_some(found)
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
            parent: None,
        });
        format!("{}/{path}.git", self.address)
    }

    /// Come [`Self::add_project`], copiando ciò che c'è in un altro.
    pub fn fork(&self, parent: &str, path: &str) -> String {
        let address = self.add_project(path, false);
        let source = self.git.repository(&format!("{parent}.git"));
        let source = source.to_str().expect("a plain folder");
        let copy = ["fetch", "--quiet", source, "+refs/heads/*:refs/heads/*"];
        self.git.git(&format!("{path}.git"), &copy);
        let mut site = self.site();
        let added = site.projects.last_mut().expect("the new project");
        added.parent = Some(parent.to_owned());
        address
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
            parent: None,
        });
    }

    /// Server da cui git riceve, e a cui invia. Per guardarci dentro, o farlo comportare male.
    pub fn git(&self) -> &GitServer {
        &self.git
    }
}
