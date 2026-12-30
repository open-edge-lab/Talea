//! Riferimenti presi uno alla volta, e tag.

use talea_core::{CommitId, CommitMessage, ReferenceName, RepositoryLayout};

use crate::error::GitError;
use crate::known_references::KnownReferences;
use crate::object_id::ObjectId;
use crate::remote_names::refuse_forbidden;
use crate::runner::{ChangingGit, Git};
use crate::work_file::folded;

const TAG: &str = "tag";

/// Riferimento indicato con il nome completo, con l'oggetto a cui porta. Un tag può portare a un oggetto
/// che lo descrive, invece che al commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedReference {
    pub name: String,
    /// Manca se il riferimento non esiste.
    target: Option<ObjectId>,
}

impl NamedReference {
    pub fn branch(name: &ReferenceName) -> String {
        format!("refs/heads/{name}")
    }

    pub fn tag(name: &ReferenceName) -> String {
        format!("refs/tags/{name}")
    }

    pub async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        name: String,
    ) -> Result<Self, GitError> {
        const COMMAND: &str = "rev-parse";
        let reading = git.reading(repository, COMMAND, ["--verify", "--quiet", &name]);
        let target = match reading.output().await {
            Ok(output) => {
                let output = String::from_utf8_lossy(&output);
                let target = ObjectId::parse(output.trim_end());
                Some(target.ok_or_else(|| GitError::InvalidOutput {
                    command: COMMAND,
                    reason: format!("unexpected answer {output:?}"),
                })?)
            }
            // Con `--quiet` è la risposta prevista quando non esiste.
            Err(GitError::Failed {
                exit_code: Some(1), ..
            }) => None,
            Err(error) => return Err(error),
        };
        Ok(Self { name, target })
    }

    /// Come [`Self::read`], per un tag: solo se git lo elenca proprio con quel nome. Dove il disco non distingue le
    /// maiuscole `V1.0` e `v1.0` sono lo stesso file, e chiedendo il secondo si otterrebbe il primo.
    pub async fn read_listed(
        git: &Git,
        repository: &RepositoryLayout,
        name: String,
    ) -> Result<Self, GitError> {
        let known = KnownReferences::read(git, repository, &[&name]).await?;
        let target = known.get(&name);
        Ok(Self { name, target })
    }

    /// Riferimento che porta a un oggetto qualsiasi: per un tag può essere quello che lo descrive.
    pub(crate) fn to(name: String, target: ObjectId) -> Self {
        let target = Some(target);
        Self { name, target }
    }

    /// Riferimento che porta direttamente a un commit.
    pub fn at(name: String, commit: CommitId) -> Self {
        let target = Some(ObjectId::of_commit(commit));
        Self { name, target }
    }

    /// Riferimento che non esiste.
    pub fn missing(name: String) -> Self {
        Self { name, target: None }
    }

    pub fn exists(&self) -> bool {
        self.target.is_some()
    }

    pub(crate) fn target(&self) -> Option<ObjectId> {
        self.target
    }

    /// Commit a cui porta un branch, se esiste.
    pub fn commit(&self) -> Option<CommitId> {
        self.target.map(ObjectId::as_commit)
    }

    /// Scrive con il suo nome un branch di un remoto che git trova solo con altre maiuscole: succede dopo che lo ha
    /// messo in un elenco, invece che in un file.
    pub async fn respell(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        name: &str,
    ) -> Result<(), GitError> {
        let places = ["--ignore-case", "--format=%(refname)", name];
        let listing = git.reader().reading(repository, "for-each-ref", places);
        let listed = listing.output().await?;
        let listed = String::from_utf8_lossy(&listed);
        for other in listed
            .lines()
            .filter(|other| *other != name && folded(other) == folded(name))
        {
            let now = Self::read(git.reader(), repository, other.to_owned()).await?;
            let nothing = Self::missing(other.to_owned());
            nothing.restore(git, repository, &now).await?;
            let own = Self {
                name: name.to_owned(),
                target: now.target,
            };
            own.restore(git, repository, &Self::missing(name.to_owned()))
                .await?;
        }
        Ok(())
    }

    /// Riporta il riferimento com'era. Se nel frattempo si è spostato da `now` git si rifiuta.
    pub async fn restore(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        now: &Self,
    ) -> Result<(), GitError> {
        let known = |target: Option<ObjectId>| {
            // Tutti zeri vuol dire "non esiste", con quante cifre servono.
            let length = self
                .target
                .or(now.target)
                .map_or(40, |id| id.to_string().len());
            target.map_or_else(|| "0".repeat(length), |id| id.to_string())
        };
        let arguments = [self.name.clone(), known(self.target), known(now.target)];
        let change = git.change(repository, "update-ref", arguments);
        // Intanto può essere in corso un commit: qui il suo stage non serve.
        change.without_stage().run().await.map(drop)
    }
}

/// Crea un tag su un commit. Con un messaggio git ne ricorda anche autore e data.
pub async fn create_tag(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
    commit: CommitId,
    message: Option<&CommitMessage>,
) -> Result<(), GitError> {
    refuse_forbidden(name)?;
    let options: &[&str] = match message {
        Some(_) => &["--annotate", "--file=-", "--cleanup=whitespace"],
        // Anche se la configurazione dell'utente chiede di firmarli tutti: servirebbe un messaggio.
        None => &["--no-sign"],
    };
    let arguments = options.iter().copied().map(str::to_owned);
    let arguments = arguments.chain([name.to_string(), commit.to_string()]);
    let text = message.map_or("", CommitMessage::as_str);
    let change = git
        .change(repository, TAG, arguments)
        .about(text.as_bytes().to_vec());
    let answer = change.answer().await?;
    if answer.exit_code == Some(0) {
        Ok(())
    } else if answer.is_name_taken() {
        let name = name.to_string();
        Err(GitError::NameTaken { name })
    } else {
        Err(answer.into_author_failure(TAG))
    }
}

pub async fn delete_tag(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
) -> Result<(), GitError> {
    let arguments = ["--delete", name.as_str()];
    git.change(repository, TAG, arguments).run().await.map(drop)
}
