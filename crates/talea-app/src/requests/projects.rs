//! A quali progetti di GitHub e GitLab portano i remoti di un repository.

use std::slice;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{
    ChangeRequestSummary, CommitId, HostingService, LocalBranch, OperationError, ProjectPath,
    ProjectPlace, ReferenceName, Remote, RemoteBranch, RepositoryId, RequestSource, Risk,
};
use talea_git::{Git, PushDestination, folded, read_destination, read_references, read_remotes};
use talea_hosting::HostingSite;

use crate::open_repositories::OpenRepository;
use crate::state::AppState;

/// Nome che si dà al remoto del progetto da cui nasce il proprio fork.
const SOURCE: &str = "upstream";

/// Un progetto di un servizio, visto da un repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct HostedProject {
    pub service: HostingService,
    pub place: ProjectPlace,
    /// Remoto che ci porta. Manca se il repository non ne ha, come per il progetto da cui nasce un fork.
    pub remote: Option<String>,
}

/// I progetti di un repository, per cui l'utente ha un account.
#[derive(Debug)]
pub struct HostedProjects {
    /// Per primo quello in cui di solito si aprono le richieste.
    pub known: Vec<HostedProject>,
    /// Servizio a cui porta un remoto, se l'utente non ha un account per nessuno.
    pub without_account: Option<HostingSite>,
    repository: Arc<OpenRepository>,
    git: Git,
    remotes: Vec<Remote>,
    branches: Vec<LocalBranch>,
    remote_branches: Vec<RemoteBranch>,
}

/// Branch locale in cui provare una richiesta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialBranch {
    pub name: ReferenceName,
    /// Remoto con il branch della richiesta, se si può seguire.
    pub remote: Option<ReferenceName>,
}

impl HostedProjects {
    pub async fn read(state: &AppState, id: &RepositoryId) -> Result<Self, OperationError> {
        let repository = state.repository(id).await?;
        let (git, layout) = (state.git().await?, repository.layout());
        let reading = async {
            let found = tokio::try_join!(read_remotes(git, layout), read_references(git, layout));
            found.map_err(OperationError::from)
        };
        let reading = repository.queue().run(Risk::Read, reading);
        let (remotes, references) = reading.await?;
        let mut remotes = remotes.all;
        remotes.sort_by_key(|remote| match remote.name.as_str() {
            SOURCE => 0,
            "origin" => 1,
            _ => 2,
        });
        let accounts = state.accounts();
        let sites = accounts.sites().await?;
        let mut projects = Self {
            known: Vec::new(),
            without_account: None,
            git: git.clone(),
            repository: Arc::clone(&repository),
            remotes,
            branches: references.branches,
            remote_branches: references.remote_branches,
        };
        projects.known = projects.reached_from(&sites);
        if projects.known.is_empty() {
            let mut public = accounts.public_sites();
            let leads_there = |site: &&HostingSite| {
                let reached = projects.reached_from(slice::from_ref(*site));
                !reached.is_empty()
            };
            let reached = public.find(leads_there);
            projects.without_account = reached.cloned();
        }
        Ok(projects)
    }

    /// Progetti di alcuni servizi, ognuno una volta sola.
    fn reached_from(&self, sites: &[HostingSite]) -> Vec<HostedProject> {
        let mut found: Vec<HostedProject> = Vec::new();
        for remote in &self.remotes {
            let project = sites.iter().find_map(|site| {
                let project = ProjectPath::of_remote(site.service, &site.server, &remote.url)?;
                Some((site, project))
            });
            let Some((HostingSite { service, server }, project)) = project else {
                continue;
            };
            let place = ProjectPlace {
                server: server.clone(),
                project,
            };
            if found.iter().all(|known| !is_same(&known.place, &place)) {
                found.push(HostedProject {
                    service: *service,
                    place,
                    remote: Some(remote.name.clone()),
                });
            }
        }
        found
    }

    /// Un progetto qualsiasi, con il remoto che ci porta se c'è.
    pub fn at(&self, service: HostingService, place: &ProjectPlace) -> HostedProject {
        let known = self.known.iter().find(|known| is_same(&known.place, place));
        known.cloned().unwrap_or_else(|| HostedProject {
            service,
            place: place.clone(),
            remote: None,
        })
    }

    /// Branch locale in cui provare una richiesta: quello che già segue il suo, uno con lo stesso nome, oppure uno con
    /// il suo numero se il nome è già preso, se si confonde con un altro o se non c'è nulla da seguire.
    pub async fn trial_branch(
        &self,
        hosted: &HostedProject,
        request: &ChangeRequestSummary,
    ) -> Result<TrialBranch, OperationError> {
        let remote = self.remote_of(hosted, request);
        let remote = remote.filter(|remote| !self.is_confusing(remote, &request.branch));
        let Some(remote) = remote else {
            return Ok(numbered_branch(hosted.service, request));
        };
        let followed = format!("{remote}/{}", request.branch);
        let is_named = |branch: &&LocalBranch| branch.name == request.branch.as_str();
        let follows = |branch: &&LocalBranch| branch.upstream.as_ref() == Some(&followed);
        let branches = self.branches.iter();
        let following = branches
            .clone()
            .find(|branch| follows(branch) && is_named(branch))
            .or_else(|| branches.clone().find(follows))
            .and_then(|branch| ReferenceName::parse(branch.name.as_str()));
        let name = match (following, branches.clone().find(is_named)) {
            (Some(name), _) => name,
            (None, Some(same)) if !self.is_sent_as(same, &remote, request).await? => {
                return Ok(numbered_branch(hosted.service, request));
            }
            _ => request.branch.clone(),
        };
        let remote = Some(remote);
        Ok(TrialBranch { name, remote })
    }

    /// Vero se il nome di un branch, che può averlo scelto uno sconosciuto, qui indicherebbe anche altro. Dove il sistema
    /// non distingue le maiuscole `Main` e `main` sono lo stesso file: scaricando il primo si riscriverebbe il secondo. E
    /// dal terminale un branch `origin/main` prenderebbe il posto di quello del remoto, e uno che si chiama `1a2b3c4`
    /// quello di un commit.
    fn is_confusing(&self, remote: &ReferenceName, name: &ReferenceName) -> bool {
        /// Le cifre con cui git comincia ad accettare l'inizio di un identificatore.
        const FEWEST_DIGITS: usize = 4;
        let is_digit = |digit: char| digit.is_ascii_hexdigit();
        if name.as_str().len() >= FEWEST_DIGITS && name.as_str().chars().all(is_digit) {
            return true;
        }
        let own = self.branches.iter().map(|branch| branch.name.as_str());
        let known = self.remote_branches.iter();
        let known = known.filter(|branch| branch.remote == remote.as_str());
        let known = known.map(|branch| branch.name.as_str());
        let mut remotes = self.remotes.iter();
        own.chain(known)
            .any(|known| is_another_way_to_write(known, name.as_str()))
            || remotes.any(|remote| {
                let folder = folded(name.as_str());
                folder.starts_with(&format!("{}/", folded(&remote.name)))
            })
    }

    /// Vero se un branch locale con lo stesso nome è proprio quello della richiesta: chi lavora partendo da
    /// `origin/main` può continuare a seguire quello, e inviare altrove.
    async fn is_sent_as(
        &self,
        branch: &LocalBranch,
        remote: &ReferenceName,
        request: &ChangeRequestSummary,
    ) -> Result<bool, OperationError> {
        if branch.commit == request.head {
            return Ok(true);
        }
        let (git, layout) = (&self.git, self.repository.layout());
        let reading = read_destination(git, layout, &branch.name);
        let destination = self.repository.queue().run(Risk::Read, reading).await?;
        Ok(match destination {
            PushDestination::Known(to) => to.remote == remote.as_str() && to.name == request.branch,
            PushDestination::Undecided { .. } => false,
        })
    }

    /// Progetto a cui porta un remoto, se sta su un certo servizio.
    pub fn project_of(&self, remote: &str, site: &HostingSite) -> Option<ProjectPath> {
        let remote = self.remotes.iter().find(|known| known.name == remote)?;
        ProjectPath::of_remote(site.service, &site.server, &remote.url)
    }

    /// Dove si trova qui un branch di un progetto. Se nessun remoto ci porta, vale quello di un altro remoto: di solito
    /// è la sua copia.
    pub fn known_tip(&self, hosted: &HostedProject, branch: &ReferenceName) -> Option<CommitId> {
        let known = || self.remote_branches.iter();
        let named = known().filter(|known| known.name == branch.as_str());
        let own = named
            .clone()
            .find(|known| Some(&known.remote) == hosted.remote.as_ref());
        own.or_else(|| named.clone().next())
            .map(|known| known.commit)
    }

    /// Remoto con il branch di una richiesta. Può essere quello di un collega.
    fn remote_of(
        &self,
        hosted: &HostedProject,
        request: &ChangeRequestSummary,
    ) -> Option<ReferenceName> {
        let project = match &request.source {
            RequestSource::SameProject => hosted.place.project.clone(),
            RequestSource::Fork { project } => project.clone(),
            RequestSource::Unknown => return None,
        };
        let place = ProjectPlace {
            server: hosted.place.server.clone(),
            project,
        };
        ReferenceName::parse(self.at(hosted.service, &place).remote?)
    }

    /// Vero se è il progetto da cui l'utente ha detto che nasce il suo.
    pub fn is_source(hosted: &HostedProject) -> bool {
        hosted.remote.as_deref() == Some(SOURCE)
    }
}

/// Branch per una richiesta che arriva da un progetto senza un remoto.
pub fn numbered_branch(service: HostingService, request: &ChangeRequestSummary) -> TrialBranch {
    let name = numbered_names(service, request.number).next();
    TrialBranch {
        name: name.unwrap_or_else(|| request.branch.clone()),
        remote: None,
    }
}

/// Nomi per provare una richiesta: `pr/12`, e se è già di altri `pr/12-2`.
pub fn numbered_names(service: HostingService, number: u32) -> impl Iterator<Item = ReferenceName> {
    const MOST: u32 = 99;
    let folder = match service {
        HostingService::GitHub => "pr",
        HostingService::GitLab => "mr",
    };
    let first = format!("{folder}/{number}");
    let others = (2..=MOST).map(move |count| format!("{folder}/{number}-{count}"));
    [first]
        .into_iter()
        .chain(others)
        .filter_map(ReferenceName::parse)
}

/// Vero se per questo sistema due nomi sono lo stesso, o lo è una delle cartelle in cui stanno, ma sono scritti in modo
/// diverso. O se dove uno è un branch l'altro ha una cartella.
fn is_another_way_to_write(one: &str, other: &str) -> bool {
    let parts = one.split('/').zip(other.split('/'));
    let mut alike = parts.take_while(|(one, other)| folded(one) == folded(other));
    if alike.any(|(one, other)| one != other) {
        return true;
    }
    let is_folder =
        |name: &str, inside: &str| folded(inside).starts_with(&format!("{}/", folded(name)));
    is_folder(one, other) || is_folder(other, one)
}

fn is_same(one: &ProjectPlace, other: &ProjectPlace) -> bool {
    one.server == other.server && one.project.is_same_as(other.project.as_str())
}

#[cfg(test)]
mod tests {
    use super::is_another_way_to_write;

    #[test]
    fn names_that_the_system_confuses_are_noticed() {
        for (one, other) in [("main", "main/x"), ("team/app", "team")] {
            assert!(is_another_way_to_write(one, other), "{one} {other}");
        }
        for (one, other) in [("main", "main"), ("main", "mainly"), ("a/b", "a/c")] {
            assert!(!is_another_way_to_write(one, other), "{one} {other}");
        }
        let is_confused = cfg!(any(windows, target_os = "macos"));
        for (one, other) in [("main", "Main"), ("feature/one", "Feature/two")] {
            assert_eq!(is_another_way_to_write(one, other), is_confused);
        }
    }
}
