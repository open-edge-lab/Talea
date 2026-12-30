//! Ritorno indietro da una modifica ai remoti.

use talea_core::{OperationError, ReferenceName};
use talea_git::{
    GitError, RemoteBranches, SettingsChange, read_local_settings, read_remotes, remove_remote,
    rename_remote,
};

use crate::changes::ChangeTurn;

/// Ogni variante conosce lo stato lasciato dalla modifica, e parte solo se è ancora quello.
#[derive(Debug, Clone)]
pub enum RemoteInverse {
    /// Toglie un remoto appena aggiunto, con i branch che nel frattempo ha portato.
    Remove {
        name: ReferenceName,
        added: SettingsChange,
    },
    Rename {
        from: ReferenceName,
        to: ReferenceName,
    },
    /// Rimette un indirizzo, o il branch che si seguiva.
    Settings(SettingsChange),
    /// Rimette un remoto tolto, con i branch che qui ricordavano dove si trovavano i suoi.
    Restore {
        removed: SettingsChange,
        branches: RemoteBranches,
    },
}

impl RemoteInverse {
    pub async fn is_as_left(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        Ok(match self {
            Self::Rename { from, to } => has(turn, from).await? && !has(turn, to).await?,
            Self::Remove { added: change, .. }
            | Self::Settings(change)
            | Self::Restore {
                removed: change, ..
            } => {
                let now = read_local_settings(turn.git().reader(), turn.layout()).await?;
                change.is_as_left(&now)
            }
        })
    }

    pub async fn is_done(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        Ok(match self {
            Self::Remove { name, .. } => !has(turn, name).await?,
            Self::Rename { from, to } => !has(turn, from).await? && has(turn, to).await?,
            Self::Settings(change)
            | Self::Restore {
                removed: change, ..
            } => {
                let now = read_local_settings(turn.git().reader(), turn.layout()).await?;
                change.is_taken_back(&now)
            }
        })
    }

    pub async fn apply(&self, turn: &ChangeTurn) -> Result<(), GitError> {
        let (git, layout) = (turn.git(), turn.layout());
        match self {
            Self::Remove { name, .. } => remove_remote(git, layout, name).await,
            Self::Rename { from, to } => {
                rename_remote(git, layout, from, to).await?;
                let names = turn.repository().network().remote_names();
                names.rename(layout, from.as_str(), to.as_str());
                Ok(())
            }
            Self::Settings(change) => change.take_back(git, layout).await,
            Self::Restore { removed, branches } => {
                removed.take_back(git, layout).await?;
                branches.create(git, layout).await
            }
        }
    }
}

async fn has(turn: &ChangeTurn, name: &ReferenceName) -> Result<bool, GitError> {
    let remotes = read_remotes(turn.git().reader(), turn.layout()).await?;
    Ok(remotes.named(name.as_str()).is_some())
}
