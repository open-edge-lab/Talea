//! Le richieste di unione di un servizio finto. I loro commit sono veri, e stanno nei repository dei progetti.

use super::{HostingServer, Site};
use crate::git_server::GitServer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestCheck {
    Running,
    Passed,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestOpinion {
    Approved,
    ChangesRequested,
    Commented,
}

/// Che cosa impedisce di unire una richiesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestObstacle {
    Conflicts,
    ReviewMissing,
    Outdated,
}

#[derive(Debug, Clone)]
pub struct TestRequest {
    /// Progetto in cui va unita, come `team/app`.
    pub project: String,
    pub number: u32,
    pub title: String,
    pub body: String,
    /// Chi l'ha aperta. Se non è iscritto, il suo account non c'è più.
    pub author: String,
    pub branch: String,
    pub into: String,
    /// Progetto da cui arriva, se è un altro.
    pub fork: Option<String>,
    pub is_draft: bool,
    pub checks: Vec<(String, TestCheck)>,
    pub reviews: Vec<(String, TestOpinion, String)>,
    /// A chi è stata chiesta una revisione, e non l'ha ancora data.
    pub asked: Vec<String>,
    pub obstacle: Option<TestObstacle>,
    pub comments: u32,
    /// Chi ha scritto qualcosa, e che cosa.
    pub notes: Vec<(String, String)>,
    pub is_open: bool,
}

impl Default for TestRequest {
    fn default() -> Self {
        Self {
            project: "team/app".to_owned(),
            number: 1,
            title: "Something new".to_owned(),
            body: String::new(),
            author: "giulia".to_owned(),
            branch: "topic".to_owned(),
            into: "main".to_owned(),
            fork: None,
            is_draft: false,
            checks: Vec::new(),
            reviews: Vec::new(),
            asked: Vec::new(),
            obstacle: None,
            comments: 0,
            notes: Vec::new(),
            is_open: true,
        }
    }
}

impl TestRequest {
    fn source(&self) -> String {
        let project = self.fork.as_ref().unwrap_or(&self.project);
        format!("{project}.git")
    }

    /// Vero se è fra i revisori, che abbia già risposto o no.
    pub(super) fn is_reviewed_by(&self, login: &str) -> bool {
        let given = self.reviews.iter().any(|(reviewer, ..)| reviewer == login);
        given || self.asked.iter().any(|asked| asked == login)
    }

    /// Ultimo commit del branch da unire. Se nel frattempo è stato eliminato, quello che si ricorda.
    pub(super) fn head(&self, git: &GitServer) -> Option<String> {
        let branch = format!("refs/heads/{}", self.branch);
        let known = format!("refs/pull/{}/head", self.number);
        let read = |repository: &str, name: &str| {
            let found = git.git(
                repository,
                &["for-each-ref", "--format=%(objectname)", name],
            );
            (!found.is_empty()).then_some(found)
        };
        read(&self.source(), &branch).or_else(|| read(&format!("{}.git", self.project), &known))
    }

    /// Un servizio tiene l'ultimo commit di ogni richiesta fra i riferimenti del progetto, anche se arriva da un altro.
    pub(super) fn keep_head(&self, git: &GitServer) {
        if self.head(git).is_none() {
            return;
        }
        let source = git.repository(&self.source());
        let source = source.to_str().expect("a plain folder");
        for place in ["pull", "merge-requests"] {
            let copy = format!(
                "+refs/heads/{}:refs/{place}/{}/head",
                self.branch, self.number
            );
            let project = format!("{}.git", self.project);
            git.git(&project, &["fetch", "--quiet", source, &copy]);
        }
    }
}

impl Site {
    pub(super) fn request(&self, project: &str, number: u32) -> Option<&TestRequest> {
        let mut requests = self.requests_of(project);
        requests.find(|request| request.number == number)
    }

    /// Quelle di un progetto, dall'ultima aggiunta.
    pub(super) fn requests_of(&self, project: &str) -> impl Iterator<Item = &TestRequest> {
        let requests = self.change_requests.iter().rev();
        requests.filter(move |request| request.project == project)
    }
}

impl HostingServer {
    /// Aggiunge una richiesta. Il suo branch deve esserci già.
    pub fn add_request(&self, request: TestRequest) {
        request.keep_head(&self.git);
        self.site().change_requests.push(request);
    }

    /// Cambia una richiesta che c'è già.
    pub fn change_request(&self, number: u32, change: impl FnOnce(&mut TestRequest)) {
        let mut site = self.site();
        let mut requests = site.change_requests.iter_mut();
        change(requests.find(|it| it.number == number).expect("a request"));
    }

    pub fn request(&self, number: u32) -> TestRequest {
        let site = self.site();
        let mut requests = site.change_requests.iter();
        let found = requests.find(|request| request.number == number);
        found.expect("a request").clone()
    }

    /// Crea un commit che scrive un file, in cima a un branch o a `main` se il branch non c'è. Restituisce chi è.
    pub fn commit(&self, project: &str, branch: &str, file: &str, content: &str) -> String {
        self.commit_as("100644", (project, branch), (file, content))
    }

    /// Come [`Self::commit`], per un programma da avviare.
    pub fn commit_script(&self, project: &str, branch: &str, file: &str, commands: &str) -> String {
        let content = format!("#!/bin/sh\n{commands}\n");
        self.commit_as("100755", (project, branch), (file, &content))
    }

    fn commit_as(
        &self,
        mode: &str,
        (project, branch): (&str, &str),
        (file, content): (&str, &str),
    ) -> String {
        let repository = format!("{project}.git");
        let folder = self.git.repository(&repository);
        let git = |arguments: &[&str]| self.git.git(&repository, arguments);
        let written = folder.join("content-of-the-test");
        std::fs::write(&written, content).expect("content of the file");
        let blob = git(&["hash-object", "-w", "content-of-the-test"]);
        let tip = |name: &str| {
            let name = format!("refs/heads/{name}");
            let found = git(&["for-each-ref", "--format=%(objectname)", &name]);
            (!found.is_empty()).then_some(found)
        };
        let parent = tip(branch).or_else(|| tip("main"));
        match &parent {
            Some(parent) => git(&["read-tree", parent]),
            None => git(&["read-tree", "--empty"]),
        };
        let entry = format!("{mode},{blob},{file}");
        git(&["update-index", "--add", "--cacheinfo", &entry]);
        let tree = git(&["write-tree"]);
        let message = format!("Write {file}");
        let identity = [
            "-c",
            "user.name=Bruno Conti",
            "-c",
            "user.email=bruno@example.com",
        ];
        let mut arguments = identity.to_vec();
        arguments.extend(["commit-tree", &tree, "-m", &message]);
        if let Some(parent) = &parent {
            arguments.extend(["-p", parent]);
        }
        let commit = git(&arguments);
        git(&["update-ref", &format!("refs/heads/{branch}"), &commit]);
        for request in &self.site().change_requests {
            request.keep_head(&self.git);
        }
        commit
    }
}
