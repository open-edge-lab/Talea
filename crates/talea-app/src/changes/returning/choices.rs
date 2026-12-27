//! Ciò che l'utente ha scritto mentre sceglieva fra le sue modifiche e quelle arrivate.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{StagedFiles, Stamps, is_work_file, staged_as_in, written_from};

use super::Returning;
use crate::changes::ChangeTurn;
use crate::changes::local_work::{LocalWork, Scope};

/// Vero se nei file tornati c'è qualcosa che non si ritroverebbe altrove. Scegliere una delle due versioni si rifà in un
/// attimo, ciò che si è scritto a mano no.
pub async fn has_writing(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    known: &Returning,
) -> Result<bool, OperationError> {
    let Some(left) = &known.left else {
        return Ok(false);
    };
    let changed = left.now(turn).await?.unlike(left, left);
    is_unique(turn, status, known.returned.stash, changed).await
}

/// Vero se uno di questi file, nella cartella o in stage, non è come nell'ultimo commit né come nello stash.
pub async fn is_unique(
    turn: &ChangeTurn,
    status: &WorkTreeStatus,
    stash: CommitId,
    files: BTreeSet<RepositoryPath>,
) -> Result<bool, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    // Di un conflitto aperto lo stage contiene solo le versioni di partenza.
    let is_open = |path: &RepositoryPath| {
        let mut open = status.conflicted.iter();
        open.any(|conflict| conflict.path == path.as_str())
    };
    let mut staged: Vec<_> = files
        .iter()
        .filter(|path| !is_open(path))
        .cloned()
        .collect();
    let present = files.into_iter().filter(|path| is_work_file(layout, path));
    let mut present: Vec<_> = present.collect();
    // Lo stage di allora è il secondo genitore dello stash, i file nuovi il terzo: può mancare.
    let of_stash = ["", "^2", "^3"].map(|parent| format!("{stash}{parent}"));
    for commit in of_stash.into_iter().chain(["HEAD".to_owned()]) {
        let known = written_from(git, layout, &commit, present.clone()).await;
        let known = known.unwrap_or_default();
        present.retain(|path| !known.contains(path));
        let known = staged_as_in(git.reader(), layout, &commit, &staged).await;
        let known = known.unwrap_or_default();
        staged.retain(|path| !known.contains(path));
    }
    Ok(!present.is_empty() || !staged.is_empty())
}

/// I file tornati, con le scelte fatte fin qui e i conflitti ancora aperti.
pub struct Choices {
    contents: LocalWork,
    stage: StagedFiles,
}

impl Choices {
    pub async fn keep(turn: &ChangeTurn, files: &ChosenFiles) -> Result<Self, OperationError> {
        Ok(Self {
            contents: LocalWork::keep(turn, files.clone(), Scope::Files).await?,
            stage: StagedFiles::read(turn.git().reader(), turn.layout(), files).await?,
        })
    }

    /// Se non riesce, all'utente interessa di più perché non si è potuto abbandonare.
    pub async fn try_to_put_back(&self, turn: &ChangeTurn) {
        let seen = Stamps::of(turn.layout(), self.contents.files().iter());
        if let Err(error) = self.contents.put_back(turn, &seen).await {
            tracing::error!(%error, "the choices on the returning changes were not put back");
        }
        if let Err(error) = self.stage.restore(turn.git(), turn.layout()).await {
            tracing::error!(%error, "the conflicts of the returning changes were not reopened");
        }
    }
}
