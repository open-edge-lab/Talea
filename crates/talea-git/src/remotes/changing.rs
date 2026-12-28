//! Aggiungere, rinominare, spostare e togliere un remoto.

use std::collections::BTreeMap;

use talea_core::{AnyBranch, ReferenceName, RemoteAddress, RepositoryLayout};

use crate::error::GitError;
use crate::kept_apart::check_kept_apart;
use crate::object_id::ObjectId;
use crate::runner::{Answer, ChangingGit, Git};
use crate::settings::read_settings;
use crate::text::{HIDDEN, without_passwords};

const COMMAND: &str = "remote";

/// Nome e indirizzo non possono sembrare opzioni: lo garantisce il loro tipo.
pub async fn add_remote(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
    address: &RemoteAddress,
) -> Result<(), GitError> {
    let arguments = ["add", name.as_str(), address.as_str()];
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    explain(answer, name)
}

/// Insieme al nome cambiano quelli dei suoi branch, e le impostazioni dei branch che lo seguono.
pub async fn rename_remote(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
    new_name: &ReferenceName,
) -> Result<(), GitError> {
    check_kept_apart(git.reader(), repository).await?;
    let arguments = ["rename", name.as_str(), new_name.as_str()];
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    explain(answer, new_name)
}

/// Cambia il posto da cui si riceve, e in cui si invia se non ce n'è un altro apposta. Se ne sono scritti altri restano:
/// git ci invia soltanto.
pub async fn change_remote_url(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
    address: &RemoteAddress,
) -> Result<(), GitError> {
    let key = format!("remote.{name}.url");
    let settings = read_settings(git.reader(), repository).await?;
    let mut known = settings.iter().filter(|setting| {
        // Quelli delle impostazioni dell'utente non si toccano.
        setting.is_from_repository && setting.key == key
    });
    let answer = if let (Some(first), Some(_)) = (known.next(), known.next()) {
        let first = pattern_of(&first.value);
        let arguments = ["--replace-all", &key, address.as_str(), &first];
        git.change(repository, "config", arguments).answer().await?
    } else {
        let arguments = ["set-url", name.as_str(), address.as_str()];
        git.change(repository, COMMAND, arguments).answer().await?
    };
    explain(answer, name)
}

/// Espressione che riconosce un indirizzo senza scriverne la password fra gli argomenti.
fn pattern_of(address: &str) -> String {
    let mut pattern = String::from("^");
    for letter in without_passwords(address).replace(HIDDEN, "\0").chars() {
        match letter {
            '\0' => pattern.push_str(".*"),
            letter if r".[]{}()*+?^$|\".contains(letter) => pattern.extend(['\\', letter]),
            letter => pattern.push(letter),
        }
    }
    pattern.push('$');
    pattern
}

/// Toglie un remoto, i branch che qui ricordano dove si trovavano i suoi, e le impostazioni di chi lo seguiva.
pub async fn remove_remote(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    name: &ReferenceName,
) -> Result<(), GitError> {
    check_kept_apart(git.reader(), repository).await?;
    let arguments = ["remove", name.as_str()];
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    explain(answer, name)
}

/// Da qui in poi, scaricando da un remoto si aggiorna anche ciò che si sa di quel branch. Serve se git ne segue solo
/// alcuni, come dopo `git clone --depth 1`.
pub async fn track_remote_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    name: &ReferenceName,
) -> Result<(), GitError> {
    // Un remoto della configurazione non può sembrare un'opzione: git non lo accetterebbe.
    let arguments = ["set-branches", "--add", remote, name.as_str()];
    let change = git.change(repository, COMMAND, arguments);
    change.without_stage().run().await.map(drop)
}

/// Fa seguire a un branch locale un branch di un remoto, o nessuno.
pub async fn follow_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    branch: &ReferenceName,
    followed: Option<&AnyBranch>,
) -> Result<(), GitError> {
    const COMMAND: &str = "branch";
    let option = match followed {
        // Il nome completo non si può confondere con quello di un tag.
        Some(followed) => format!("--set-upstream-to={}", followed.full_name()),
        None => "--unset-upstream".to_owned(),
    };
    let arguments = [option, branch.to_string()];
    let answer = git.change(repository, COMMAND, arguments).answer().await?;
    let follows_nothing = followed.is_none() && answer.stderr.contains("no upstream information");
    if answer.exit_code == Some(0) || follows_nothing {
        return Ok(());
    }
    if answer.stderr.contains("does not exist") || answer.stderr.contains("no such branch") {
        let reason = answer.stderr;
        return Err(GitError::Outdated { reason });
    }
    Err(answer.into_failure(COMMAND))
}

fn explain(answer: Answer, name: &ReferenceName) -> Result<(), GitError> {
    if answer.exit_code == Some(0) {
        Ok(())
    } else if answer.stderr.contains("already exists") {
        let name = name.to_string();
        Err(GitError::NameTaken { name })
    } else if answer.stderr.contains("No such remote") {
        let name = name.to_string();
        Err(GitError::RemoteUnknown { name })
    } else {
        Err(answer.into_failure(COMMAND))
    }
}

/// Dove si trovavano i branch di un remoto, secondo l'ultima volta che si è scaricato. I nomi sono completi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteBranches(BTreeMap<String, Place>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    Commit(ObjectId),
    /// Come `origin/HEAD`, che porta al branch principale.
    Branch(String),
}

pub async fn read_remote_branches(
    git: &Git,
    repository: &RepositoryLayout,
    remote: &ReferenceName,
) -> Result<RemoteBranches, GitError> {
    let arguments = [
        "--format=%(refname)%00%(objectname)%00%(symref)".to_owned(),
        format!("refs/remotes/{remote}/"),
    ];
    let reading = git.reading(repository, "for-each-ref", arguments);
    let output = reading.output().await?;
    let output = String::from_utf8_lossy(&output);
    let branches = output.lines().filter_map(|line| {
        let mut fields = line.split('\0');
        let (name, commit, same) = (fields.next()?, fields.next()?, fields.next()?);
        let place = if same.is_empty() {
            Place::Commit(ObjectId::parse(commit)?)
        } else {
            Place::Branch(same.to_owned())
        };
        Some((name.to_owned(), place))
    });
    Ok(RemoteBranches(branches.collect()))
}

impl RemoteBranches {
    /// Quelli che nel frattempo sono spariti.
    #[must_use]
    pub fn missing_from(mut self, now: &Self) -> Self {
        self.0.retain(|name, _| !now.0.contains_key(name));
        self
    }

    /// Li ricrea. Non devono esistere.
    pub async fn create(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<(), GitError> {
        let commits = self.0.iter().filter_map(|(name, place)| match place {
            Place::Commit(commit) => Some(format!("create {name} {commit}\n")),
            Place::Branch(_) => None,
        });
        let commands: String = commits.collect();
        if !commands.is_empty() {
            let change = git.change(repository, "update-ref", ["--stdin"]);
            change.about(commands.into_bytes()).run().await?;
        }
        for (name, place) in &self.0 {
            if let Place::Branch(same) = place {
                let change = git.change(repository, "symbolic-ref", [name, same]);
                change.run().await?;
            }
        }
        Ok(())
    }
}
