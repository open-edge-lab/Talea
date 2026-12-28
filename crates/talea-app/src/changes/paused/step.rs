//! Che cosa sta applicando un'operazione in pausa, nel punto in cui si è fermata.

use std::collections::BTreeSet;

use talea_core::{CommitId, OperationError, PausedOperation, RepositoryPath};
use talea_git::{
    GitError, Remade, Touched, read_commit, read_current, read_merge_bases, read_patched,
    read_touched, read_touched_by_merge, remake, staged_as_remade,
};

use crate::changes::ChangeTurn;

#[derive(Debug, Clone, Copy)]
pub enum Step {
    Merge(CommitId),
    /// Ciò che è cambiato fra due commit. Senza il primo è tutto quello che contiene l'altro.
    Change {
        from: Option<CommitId>,
        to: CommitId,
    },
    Patch,
    /// È fra un commit e l'altro: ciò che è in stage lo ha messo l'utente.
    Nothing,
}

impl Step {
    pub async fn read(turn: &ChangeTurn, paused: &PausedOperation) -> Result<Self, GitError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let commit = match paused {
            PausedOperation::Merge { commit, .. } => return Ok(Self::Merge(*commit)),
            PausedOperation::ApplyPatches { .. } => return Ok(Self::Patch),
            PausedOperation::WorkReturn { .. } => return Ok(Self::Nothing),
            PausedOperation::Revert { commit, .. } => *commit,
            PausedOperation::CherryPick { .. } | PausedOperation::Rebase { .. } => {
                read_current(git, layout).await?
            }
        };
        let Some(commit) = commit else {
            return Ok(Self::Nothing);
        };
        let parents = read_commit(git, layout, commit).await?.parents;
        Ok(match (paused, parents.first().copied()) {
            // Le stesse modifiche, al contrario: ciò che aveva tolto torna.
            (PausedOperation::Revert { .. }, Some(parent)) => Self::Change {
                from: Some(commit),
                to: parent,
            },
            (_, from) => Self::Change { from, to: commit },
        })
    }

    /// Commit che registra i file come arrivano.
    pub fn applied(self) -> Option<CommitId> {
        match self {
            Self::Merge(commit) | Self::Change { to: commit, .. } => Some(commit),
            Self::Patch | Self::Nothing => None,
        }
    }

    /// Commit fra cui si sceglie.
    pub fn versions(self) -> Vec<CommitId> {
        match self {
            Self::Merge(commit) => vec![commit],
            Self::Change { from, to } => from.into_iter().chain([to]).collect(),
            Self::Patch | Self::Nothing => Vec::new(),
        }
    }

    /// File che può aver cambiato.
    pub async fn touched(self, turn: &ChangeTurn) -> Result<Touched, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        Ok(match self {
            Self::Merge(commit) => {
                let bases = read_merge_bases(git, layout, commit).await?;
                read_touched_by_merge(git, layout, &bases, commit).await?
            }
            Self::Change { from, to } => read_touched(git, layout, from, to).await?,
            Self::Patch => read_patched(git, layout).await.unwrap_or_default(),
            Self::Nothing => Touched::default(),
        })
    }

    /// Fra i file indicati, quelli che lo stage contiene proprio come li ha lasciati. Lo rifà un file alla volta: uno
    /// che ha cambiato nome non lo riconosce.
    pub async fn left_among(
        self,
        turn: &ChangeTurn,
        head: CommitId,
        files: &[RepositoryPath],
    ) -> Result<BTreeSet<RepositoryPath>, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let remade = match self {
            Self::Merge(commit) => match read_merge_bases(git, layout, commit).await?[..] {
                [] => Remade::Change {
                    from: None,
                    to: commit,
                },
                [base] => Remade::Change {
                    from: Some(base),
                    to: commit,
                },
                // Git prima unisce quelli fra loro.
                _ => return Ok(BTreeSet::new()),
            },
            Self::Change { from, to } => Remade::Change { from, to },
            Self::Patch => Remade::Patch,
            Self::Nothing => return Ok(BTreeSet::new()),
        };
        Ok(staged_as_remade(git, layout, head, remade, files).await?)
    }

    /// Cartella con il suo risultato, rifatto da parte sul commit corrente. Niente se non si può: per esempio perché le
    /// due storie non hanno nulla in comune.
    pub async fn remake(self, turn: &ChangeTurn, head: CommitId) -> Option<String> {
        let (from, to) = match self {
            Self::Merge(commit) => (None, commit),
            Self::Change { from, to } => (Some(from?), to),
            Self::Patch | Self::Nothing => return None,
        };
        let remade = remake(turn.git(), turn.layout(), head, from, to).await;
        remade.unwrap_or_else(|error| {
            tracing::info!(%error, "the result of a paused operation cannot be calculated again");
            None
        })
    }
}
