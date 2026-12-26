//! Le mosse di cui è fatto un ritorno indietro.

use talea_core::{ChosenFiles, CommitId, Head, OperationError};
use talea_git::{
    GitError, Purpose, SavedFiles, SavedStage, move_head, read_head, restore_stage, save_stage,
};

use crate::changes::ChangeTurn;

/// Ciò che riporta indietro una parte del repository. Ogni variante conosce lo stato lasciato dalla
/// modifica, e parte solo se è ancora quello.
#[derive(Debug, Clone)]
pub enum Inverse {
    /// Riporta il branch corrente a un commit precedente, senza toccare stage e file.
    MoveHead { from: Head, to: Option<CommitId> },
    /// Riscrive dei file di lavoro.
    RestoreFiles {
        files: ChosenFiles,
        before: SavedFiles,
        after: SavedFiles,
    },
    /// Rimette lo stage com'era.
    RestoreStage {
        before: SavedStage,
        after: SavedStage,
    },
}

impl Inverse {
    pub async fn is_possible(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        Ok(match self {
            Self::MoveHead { from, .. } => read_head(git.reader(), layout).await? == *from,
            Self::RestoreFiles { files, after, .. } => {
                SavedFiles::read(git, layout, files, Purpose::Recognise).await? == *after
            }
            // Con dei conflitti git non lo sa nemmeno descrivere: di certo non è più quello.
            Self::RestoreStage { after, .. } => match save_stage(git, layout).await {
                Err(GitError::Failed { .. }) => false,
                stage => stage? == *after,
            },
        })
    }

    pub async fn apply(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        match self {
            Self::MoveHead { from, to } => move_head(git, layout, from, *to).await?,
            Self::RestoreFiles { before, .. } => before.restore(git, layout).await?,
            Self::RestoreStage { before, .. } => restore_stage(git, layout, *before).await?,
        }
        Ok(())
    }
}
