//! Le persone di un servizio.

use serde_json::{Value, json};
use talea_core::{CommitId, CommitPicture, HostingService, Person, ProjectPath};

use crate::error::HostingError;
use crate::talk::{ServiceCall, Talk};
use crate::texts::Shorten;
use crate::{github, gitlab};

/// Di chi è l'account.
#[derive(Debug, Clone, Copy)]
pub struct ReadViewer;

impl ServiceCall for ReadViewer {
    type Answer = Person;

    async fn make(&self, talk: Talk<'_>) -> Result<Person, HostingError> {
        let read = match talk.site.service {
            HostingService::GitHub => github::read_viewer(talk).await,
            HostingService::GitLab => gitlab::read_viewer(talk).await,
        };
        let mut viewer = read?;
        viewer.shorten();
        Ok(viewer)
    }
}

/// Di quanti commit si chiede l'autore con una domanda. GitLab ne accetta una cinquantina.
pub const MOST_AUTHORS: usize = 30;

/// L'immagine di chi ha scritto dei commit. Un servizio lo riconosce dall'email, se l'ha confermata.
#[derive(Debug, Clone)]
pub struct ReadAuthors {
    pub project: ProjectPath,
    /// Contano i primi [`MOST_AUTHORS`].
    pub commits: Vec<CommitId>,
}

impl ServiceCall for ReadAuthors {
    /// Mancano i commit che il servizio non conosce, per esempio perché non gli sono ancora stati inviati.
    type Answer = Vec<CommitPicture>;

    async fn make(&self, talk: Talk<'_>) -> Result<Vec<CommitPicture>, HostingError> {
        let commits = self.commits.iter().take(MOST_AUTHORS);
        let commits: Vec<_> = commits
            .enumerate()
            .map(|(place, commit)| (format!("c{place}"), *commit))
            .collect();
        if commits.is_empty() {
            return Ok(Vec::new());
        }
        let (query, mut variables) = match talk.site.service {
            HostingService::GitHub => (github::question_about_authors(&commits), {
                json!({ "owner": self.project.owner(), "name": self.project.name() })
            }),
            HostingService::GitLab => (gitlab::question_about_authors(&commits), {
                json!({ "project": self.project })
            }),
        };
        for (name, commit) in &commits {
            variables[name] = json!(commit);
        }
        let data: Value = talk.ask(&query, variables).await?;
        let found = match talk.site.service {
            HostingService::GitHub => &data["repository"],
            HostingService::GitLab => &data["project"]["repository"],
        };
        let described = commits.into_iter().filter_map(|(name, commit)| {
            let found = found.get(name).filter(|found| !found.is_null())?;
            let author = &found["author"];
            let address = match talk.site.service {
                HostingService::GitHub => &author["user"]["avatarUrl"],
                HostingService::GitLab => &author["avatarUrl"],
            };
            let address = address.as_str();
            let picture = address.and_then(|address| talk.pictures.recognize(talk.site, address));
            Some(CommitPicture { commit, picture })
        });
        Ok(described.collect())
    }
}

/// Una domanda che ripete la stessa parte per ogni commit, con un nome ogni volta diverso.
pub(crate) struct Repeated<'a> {
    /// Nome della domanda e primi valori, senza chiudere la parentesi.
    pub start: &'a str,
    /// Tipo del valore che indica un commit.
    pub kind: &'a str,
    /// Ciò che contiene le parti, e come si chiude.
    pub around: [&'a str; 2],
}

impl Repeated<'_> {
    pub fn about(&self, commits: &[(String, CommitId)], part: impl Fn(&str) -> String) -> String {
        let Self {
            start,
            kind,
            around: [open, close],
        } = self;
        let names = commits.iter().map(|(name, _)| name);
        let values = names.clone().map(|name| format!(", ${name}: {kind}"));
        let values = values.collect::<Vec<_>>().concat();
        let parts: String = names.map(|name| part(name)).collect();
        format!("{start}{values}) {{\n{open}{parts}{close}}}\n")
    }
}
