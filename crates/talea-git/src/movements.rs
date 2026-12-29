//! Spostamenti della testa, come li ricorda git (`git reflog`): dicono chi ha mosso il branch mentre un comando
//! lavorava.

use talea_core::{AnyBranch, CommitId, PausedOperation, RepositoryLayout};

use crate::error::GitError;
use crate::runner::Git;

/// Un rebase ne fa uno per commit. Più di così, mentre lavora un comando solo, non succedono.
const MOST: &str = "--max-count=10000";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movement {
    /// Commit a cui si è arrivati.
    pub to: CommitId,
    /// Come lo racconta il comando che l'ha fatto: `commit: Fix the pump`, `merge topic: Fast-forward`.
    pub reason: String,
}

/// Comando di Talea che muove la testa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadMover {
    /// Unisce un branch, o porta quello corrente dove si trova.
    Merge(AnyBranch),
    Rebase,
    CherryPick,
    Revert,
    /// Passa a un altro branch o commit.
    Switch,
    /// Riporta altrove il branch corrente: i commit che gli restano fuori non sono più in nessun branch.
    Reset,
}

impl HeadMover {
    /// Vero se lo spostamento può averlo fatto lui: git comincia a raccontarlo con il nome del comando.
    pub fn has_made(&self, movement: &Movement) -> bool {
        let begins = |action: &str| movement.reason.starts_with(action);
        match self {
            Self::Merge(branch) => begins(&format!("{}: ", merge_action(branch))),
            Self::Rebase => begins("rebase"),
            Self::CherryPick => begins("cherry-pick: "),
            Self::Revert => begins("revert: "),
            Self::Switch => begins("checkout: ") || begins("branch: "),
            Self::Reset => Self::Switch.has_made(movement) || begins("reset: "),
        }
    }

    /// Vero se dopo questo spostamento, che ha fatto lui, non ne fa altri. Uno successivo può raccontarsi allo stesso
    /// modo: un hook che crea un commit eredita il nome del comando.
    pub fn is_done_with(&self, movement: &Movement) -> bool {
        match self {
            Self::Merge(_) | Self::CherryPick | Self::Revert => true,
            Self::Rebase => {
                let action = movement.reason.split(':').next();
                action.is_some_and(|action| action.contains("finish"))
            }
            Self::Switch | Self::Reset => !movement.reason.starts_with("branch: "),
        }
    }
}

impl Movement {
    /// Vero se è un passo di un'operazione che si era fermata.
    pub fn is_step_of(&self, paused: &PausedOperation) -> bool {
        let actions: &[&str] = match paused {
            PausedOperation::Merge { .. } => &["commit (merge)"],
            PausedOperation::Rebase { .. } => &["rebase"],
            PausedOperation::CherryPick { .. } => &["cherry-pick", "commit (cherry-pick)"],
            // Concluderne uno a mano per git è un commit qualunque, ma il titolo lo propone lui.
            PausedOperation::Revert { .. } => &["revert", "commit: Revert \""],
            PausedOperation::ApplyPatches { .. } => &["am"],
            // Non crea commit.
            PausedOperation::WorkReturn { .. } => &[],
        };
        actions.iter().any(|action| self.reason.starts_with(action))
    }

    /// Vero se un rebase ha portato con sé un altro branch, come gli ha chiesto l'utente (`rebase.updateRefs`).
    pub fn is_along_with_a_rebase(&self) -> bool {
        self.reason == "rewritten during rebase"
    }

    /// Vero se ha corretto il commit su cui si era.
    pub fn is_correction(&self) -> bool {
        self.reason.starts_with("commit (amend)")
    }

    /// Vero se è un commit con quel titolo.
    pub fn is_commit(&self, subject: &str) -> bool {
        let told = self.reason.split_once(": ");
        told.is_some_and(|(action, told)| action.starts_with("commit") && told == subject)
    }
}

/// Con che nome registrare un'unione.
pub(crate) fn merge_action(branch: &AnyBranch) -> String {
    format!("merge {branch}")
}

/// Dal più vecchio, quelli successivi all'ultima volta che la testa era su un commit. Niente se git non se ne ricorda:
/// l'utente può averglielo chiesto.
pub async fn read_movements(
    git: &Git,
    repository: &RepositoryLayout,
    since: CommitId,
) -> Result<Option<Vec<Movement>>, GitError> {
    read_movements_of(git, repository, "HEAD", since).await
}

/// Lo stesso, per un riferimento indicato con il nome completo.
pub async fn read_movements_of(
    git: &Git,
    repository: &RepositoryLayout,
    reference: &str,
    since: CommitId,
) -> Result<Option<Vec<Movement>>, GitError> {
    let output = list(git, repository, reference, MOST).await?;
    Ok(movements_since(&output, since))
}

/// L'ultimo, se git se ne ricorda.
pub async fn read_last_movement(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Option<Movement>, GitError> {
    let output = list(git, repository, "HEAD", "--max-count=1").await?;
    Ok(output.lines().next().and_then(parse))
}

/// Una riga per spostamento, dal più recente.
async fn list(
    git: &Git,
    repository: &RepositoryLayout,
    reference: &str,
    count: &str,
) -> Result<String, GitError> {
    // Solo `log` li sa raccontare. Le altre letture non lo usano: con `log.showSignature` avvierebbe `gpg`.
    let arguments = [
        "--walk-reflogs",
        "--no-show-signature",
        count,
        "--format=%H %gs",
        reference,
        "--",
    ];
    let output = git.reading(repository, "log", arguments).output().await?;
    Ok(String::from_utf8_lossy(&output).into_owned())
}

fn movements_since(output: &str, since: CommitId) -> Option<Vec<Movement>> {
    let mut movements = Vec::new();
    for line in output.lines() {
        let movement = parse(line)?;
        if movement.to == since {
            movements.reverse();
            return Some(movements);
        }
        movements.push(movement);
    }
    None
}

fn parse(line: &str) -> Option<Movement> {
    let (commit, reason) = line.split_once(' ').unwrap_or((line, ""));
    let to = CommitId::parse(commit)?;
    let reason = reason.to_owned();
    Some(Movement { to, reason })
}

#[cfg(test)]
mod tests {
    use talea_core::CommitId;

    use super::movements_since;

    #[test]
    fn only_later_movements_count() {
        let [a, b, c] = ["a1", "b2", "c3"].map(|part| part.repeat(20));
        let since = CommitId::parse(&a).unwrap();
        let output =
            format!("{c} merge topic: Fast-forward\n{b} commit: Mine\n{a} commit: Old\n{b} x\n");
        let found = movements_since(&output, since).unwrap();
        let reasons: Vec<_> = found
            .iter()
            .map(|movement| movement.reason.as_str())
            .collect();
        assert_eq!(reasons, ["commit: Mine", "merge topic: Fast-forward"]);
        assert_eq!(movements_since(&format!("{a} \n"), since), Some(Vec::new()));
        assert_eq!(movements_since(&format!("{b} commit: Mine\n"), since), None);
        assert_eq!(movements_since("", since), None);
    }
}
