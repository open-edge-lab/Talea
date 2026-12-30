//! Da dove si comincia a lavorare in un remoto.

use std::ffi::OsString;

use talea_core::{CommitId, ReferenceName, RemoteAddress, RepositoryLayout};

use super::ObjectFormat;
use crate::error::GitError;
use crate::head::read_head;
use crate::network_failure::network_failure;
use crate::runner::{ChangingGit, Network};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteHead {
    /// Il suo branch principale.
    Branch {
        name: ReferenceName,
        commit: CommitId,
    },
    /// Un commit senza branch.
    Commit(CommitId),
    /// Da nessuna parte: di solito è vuoto.
    Nowhere,
}

impl RemoteHead {
    pub fn format(&self) -> Option<ObjectFormat> {
        match self {
            Self::Branch { commit, .. } | Self::Commit(commit) => Some(format_of(*commit)),
            Self::Nowhere => None,
        }
    }

    /// Righe come `ref: refs/heads/main<TAB>HEAD` e `<commit><TAB>HEAD`.
    fn parse(output: &str) -> Self {
        let lines = output.lines().filter_map(|line| line.split_once('\t'));
        // Un remoto può averne anche altre, dei suoi remoti.
        let own: Vec<_> = lines.filter(|(_, name)| *name == "HEAD").collect();
        let Some(commit) = own.iter().find_map(|(value, _)| CommitId::parse(value)) else {
            return Self::Nowhere;
        };
        let mut branches = own.iter().filter_map(|(value, _)| {
            let name = value.strip_prefix("ref: refs/heads/")?;
            ReferenceName::parse(name)
        });
        match branches.next() {
            Some(name) => Self::Branch { name, commit },
            None => Self::Commit(commit),
        }
    }
}

fn format_of(commit: CommitId) -> ObjectFormat {
    match commit {
        CommitId::Sha1(_) => ObjectFormat::Sha1,
        CommitId::Sha256(_) => ObjectFormat::Sha256,
    }
}

pub async fn read_remote_head(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    network: &Network,
) -> Result<RemoteHead, GitError> {
    const COMMAND: &str = "ls-remote";
    let arguments = ["--symref", "--end-of-options", remote, "HEAD"];
    let change = git.change(repository, COMMAND, arguments);
    let answer = change.over(network).answer().await?;
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    Ok(RemoteHead::parse(&String::from_utf8_lossy(&answer.stdout)))
}

/// Branch che un remoto vuoto propone per il primo commit. Lo dice solo a chi clona, non a `git ls-remote`.
pub async fn read_waiting_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    address: &RemoteAddress,
    network: &Network,
) -> Result<Option<ReferenceName>, GitError> {
    const COMMAND: &str = "clone";
    let place = repository.git_dir().join("talea-waiting-branch");
    // Se intanto qualcuno ha inviato qualcosa, ne arriva poco.
    let options = ["--bare", "--quiet", "--depth=1", "--single-branch"];
    let options = options.into_iter().chain(["--no-tags", "--template="]);
    let arguments = options
        .chain(["--end-of-options", address.as_str()])
        .map(OsString::from)
        .chain([place.clone().into_os_string()]);
    let change = git.change(repository, COMMAND, arguments).over(network);
    let answer = change.answer().await?;
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    let copy = RepositoryLayout::Bare {
        git_dir: place.clone(),
    };
    let head = read_head(git.reader(), &copy).await;
    if let Err(error) = std::fs::remove_dir_all(&place) {
        tracing::warn!(%error, "an empty copy of the remote was left behind");
    }
    Ok(head?.branch().and_then(ReferenceName::parse))
}

#[cfg(test)]
mod tests {
    use super::{ObjectFormat, RemoteHead};

    #[test]
    fn the_main_branch_is_the_one_the_remote_says() {
        let [short, long] = [40, 64].map(|length| "a".repeat(length));
        let told = |lines: &[&str]| RemoteHead::parse(&lines.join("\n"));
        let head = |id: &str| format!("{id}\tHEAD");
        let main = "ref: refs/heads/feature/main\tHEAD";
        let sha1 = told(&[main, &head(&short)]);
        assert_eq!(sha1.format(), Some(ObjectFormat::Sha1));
        let RemoteHead::Branch { name, commit } = sha1 else {
            panic!("a branch was expected");
        };
        assert_eq!(
            (name.as_str(), commit.to_string()),
            ("feature/main", short.clone())
        );
        let sha256 = told(&[main, &head(&long)]);
        assert_eq!(sha256.format(), Some(ObjectFormat::Sha256));

        let detached = told(&[&head(&short)]);
        assert!(matches!(detached, RemoteHead::Commit(_)));
        // Un remoto che è a sua volta un clone ha anche questa.
        let other = format!("{short}\trefs/remotes/origin/HEAD");
        assert_eq!(told(&[&other]), RemoteHead::Nowhere);
        assert_eq!(told(&[]), RemoteHead::Nowhere);
        assert_eq!(told(&[]).format(), None);
    }
}
