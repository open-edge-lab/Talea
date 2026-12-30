//! Inviare a un remoto.
//!
//! Non usa mai `--force`: chi sostituisce o elimina qualcosa dice che cosa si aspetta di trovarci, e se nel frattempo è
//! cambiato git si ferma.

mod answer;
mod destination;
mod own_rewrite;

use talea_core::{AnyBranch, CommitId, ReferenceName, RepositoryLayout};

use self::answer::Report;
pub use self::answer::{PushAnswer, Sent};
pub use self::destination::{
    PushDestination, keeps_receiving_elsewhere, read_destination, remember_destination,
};
pub use self::own_rewrite::is_own_rewrite;
use crate::error::GitError;
use crate::exclusive_commits::count_commits;
use crate::named_references::NamedReference;
use crate::object_id::ObjectId;
use crate::runner::{ChangingGit, Network};

const COMMAND: &str = "push";

/// Che cosa cambiare in un remoto. I nomi sono completi, come `refs/heads/main`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    /// Manca se si elimina.
    source: Option<String>,
    target: String,
    /// Che cosa si deve trovare nel remoto, per sostituirlo o eliminarlo.
    expected: Option<ObjectId>,
    with_tags: bool,
    is_followed: bool,
}

impl Push {
    /// Fa avanzare un branch del remoto fino a quello locale, o lo crea.
    pub fn branch(branch: &str, name: &ReferenceName) -> Self {
        Self {
            source: Some(format!("refs/heads/{branch}")),
            target: format!("refs/heads/{name}"),
            expected: None,
            with_tags: false,
            is_followed: false,
        }
    }

    /// Niente se qui non c'è. Si invia l'oggetto, e non il nome: il disco può dare a quel nome il tag di un altro.
    pub fn tag(tag: &NamedReference) -> Option<Self> {
        Some(Self {
            source: Some(tag.target()?.to_string()),
            target: tag.name.clone(),
            expected: None,
            with_tags: false,
            is_followed: false,
        })
    }

    /// Elimina un branch del remoto, se si trova ancora a quel commit.
    pub fn branch_deletion(name: &ReferenceName, expected: CommitId) -> Self {
        Self::deletion(format!("refs/heads/{name}"), ObjectId::of_commit(expected))
    }

    /// Elimina un tag dal remoto, se è lo stesso che c'è qui. Niente se qui non c'è.
    pub fn tag_deletion(tag: &NamedReference) -> Option<Self> {
        Some(Self::deletion(tag.name.clone(), tag.target()?))
    }

    fn deletion(target: String, expected: ObjectId) -> Self {
        Self {
            source: None,
            target,
            expected: Some(expected),
            with_tags: false,
            is_followed: false,
        }
    }

    /// Prende il posto di ciò che c'è, se è ancora quel commit.
    #[must_use]
    pub fn replacing(self, expected: CommitId) -> Self {
        let expected = Some(ObjectId::of_commit(expected));
        Self { expected, ..self }
    }

    /// Insieme ai commit vanno i loro tag, se hanno un messaggio: gli altri di solito sono appunti di chi li ha messi.
    #[must_use]
    pub fn with_tags(self, with_tags: bool) -> Self {
        Self { with_tags, ..self }
    }

    /// Da qui in poi il branch locale segue quello del remoto.
    #[must_use]
    pub fn followed(self, is_followed: bool) -> Self {
        Self {
            is_followed,
            ..self
        }
    }

    /// Il branch locale, e quello del remoto che da qui in poi segue. Il primo nome è completo.
    pub(crate) fn followed_branch(&self) -> Option<(&str, &str)> {
        let source = self.source.as_deref().filter(|_| self.is_followed)?;
        Some((source, self.target.strip_prefix("refs/heads/")?))
    }

    fn arguments(&self, remote: &str) -> Vec<String> {
        let Self {
            source,
            target,
            expected,
            with_tags,
            is_followed,
        } = self;
        let mut arguments = vec!["--porcelain".to_owned(), "--progress".to_owned()];
        arguments.extend(with_tags.then(|| "--follow-tags".to_owned()));
        arguments.extend(is_followed.then(|| "--set-upstream".to_owned()));
        let expected = expected.iter();
        arguments.extend(expected.map(|object| format!("--force-with-lease={target}:{object}")));
        let source = source.as_deref().unwrap_or_default();
        arguments.push("--end-of-options".to_owned());
        arguments.push(remote.to_owned());
        arguments.push(format!("{source}:{target}"));
        arguments
    }
}

/// `remote` è fra quelli di [`crate::read_remotes`].
pub async fn push(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    push: &Push,
    network: &Network,
) -> Result<PushAnswer, GitError> {
    let change = git.change(repository, COMMAND, push.arguments(remote));
    let answer = change.over(network).answer().await?;
    let report = Report::parse(answer, &push.target)?;
    let commits = match report.advanced() {
        // Il branch è già inviato: se non si riesce a contare, non vuol dire che non sia andata bene.
        Some(range) => count_commits(git.reader(), repository, &[range]).await.ok(),
        None => None,
    };
    Ok(report.into_answer(commits))
}

/// Dimentica un branch remoto che nel remoto non c'è più, se da allora non si è spostato.
pub async fn forget_remote_branch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    branch: &AnyBranch,
    commit: CommitId,
) -> Result<(), GitError> {
    let arguments = ["-d".to_owned(), branch.full_name(), commit.to_string()];
    let change = git.change(repository, "update-ref", arguments);
    change.without_stage().run().await.map(drop)
}

#[cfg(test)]
mod tests {
    use talea_core::{CommitId, ReferenceName};

    use super::{NamedReference, Push};

    #[test]
    fn whoever_replaces_something_says_what_he_expects() {
        let commit = CommitId::parse(&"a".repeat(40)).unwrap();
        let name = ReferenceName::parse("topic").unwrap();
        let options = |push: &Push| {
            let arguments = push.arguments("origin");
            let end = arguments.iter().position(|one| one == "--end-of-options");
            let (options, rest) = arguments.split_at(end.unwrap());
            assert_eq!(rest[1], "origin");
            (options[2..].join(" "), rest[2].clone())
        };
        let lease = format!("--force-with-lease=refs/heads/topic:{commit}");
        let plain = Push::branch("mine", &name);
        let tag = NamedReference::at(NamedReference::tag(&name), commit);
        let sent_tag = format!("{commit}:refs/tags/topic");
        for (push, expected, names) in [
            (plain.clone(), "", "refs/heads/mine:refs/heads/topic"),
            (
                plain.clone().with_tags(true).followed(true),
                "--follow-tags --set-upstream",
                "refs/heads/mine:refs/heads/topic",
            ),
            (
                plain.replacing(commit),
                &lease,
                "refs/heads/mine:refs/heads/topic",
            ),
            (
                Push::branch_deletion(&name, commit),
                &lease,
                ":refs/heads/topic",
            ),
            (Push::tag(&tag).unwrap(), "", &sent_tag),
        ] {
            assert_eq!(options(&push), (expected.to_owned(), names.to_owned()));
        }
    }
}
