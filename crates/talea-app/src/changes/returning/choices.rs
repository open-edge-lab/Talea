//! Ciò che l'utente ha scritto mentre sceglieva fra le sue modifiche e quelle arrivate.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath};
use talea_git::{KnownContents, StagedFiles, Stamps, stash_files};

use super::Returning;
use crate::changes::ChangeTurn;
use crate::changes::local_work::{LocalWork, Scope};

/// Vero se nei file tornati c'è qualcosa che non si ritroverebbe altrove. Scegliere una delle due versioni si rifà in
/// un attimo, ciò che si è scritto a mano no.
pub async fn has_writing(turn: &ChangeTurn, known: &Returning) -> Result<bool, OperationError> {
    let Some(left) = &known.left else {
        return Ok(false);
    };
    let changed = left.now(turn).await?.unlike(left, left);
    is_unique(turn, known.returned.stash, left.stage(), changed).await
}

/// Vero se uno di questi file, nella cartella o in stage, contiene qualcosa che non è né nell'ultimo commit né nello
/// stash, né fra le versioni che git ha messo in `stage` quando le modifiche sono tornate: può averle già unite in
/// parte.
///
/// Il nome può essere un altro: quando un file e una cartella si contendono lo stesso posto, git ne inventa uno.
pub async fn is_unique(
    turn: &ChangeTurn,
    stash: CommitId,
    stage: Option<&StagedFiles>,
    files: BTreeSet<RepositoryPath>,
) -> Result<bool, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let names = stash_files(git.reader(), layout, stash).await?;
    let names = names.iter().map(String::as_str);
    let names: Vec<_> = names
        .chain(files.iter().map(RepositoryPath::as_str))
        .collect();
    // Lo stage di allora è il secondo genitore dello stash, i file nuovi il terzo: può mancare.
    let versions = ["", "^2", "^3"].map(|parent| format!("{stash}{parent}"));
    let versions: Vec<_> = versions.into_iter().chain(["HEAD".to_owned()]).collect();
    let mut known = KnownContents::registered(git.reader(), layout, &versions, &names).await;
    known = match stage {
        Some(stage) => known.and_staged(stage),
        // Talea è stata chiusa, e si ricorda solo delle scelte.
        None => known.and_chosen(layout),
    };
    let files: Vec<_> = files.into_iter().collect();
    Ok(known.among(git, layout, &files).await?.len() < files.len())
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

    /// Quando erano stati scritti i file.
    pub fn stamps(&self) -> &Stamps {
        self.contents.stamps()
    }

    /// Dopo un abbandono non riuscito, che ha già rimesso ciò che aveva messo da parte. Restano i file che mancano, e
    /// quelli che contengono la versione di uno dei commit indicati, fra cui si stava muovendo: gli altri può averli
    /// salvati l'utente. Se non riesce, a lui interessa di più perché non si è potuto abbandonare.
    pub async fn try_to_put_back(&self, turn: &ChangeTurn, versions: &[CommitId]) {
        let versions: Vec<_> = versions.iter().map(CommitId::to_string).collect();
        self.contents
            .put_exact_back(turn, &versions, |_| true)
            .await;
        if let Err(error) = self.contents.put_missing_back(turn, |_| true).await {
            tracing::error!(%error, "the choices on the returning changes were not put back");
        }
        if let Err(error) = self.stage.restore(turn.git(), turn.layout()).await {
            tracing::error!(%error, "the conflicts of the returning changes were not reopened");
        }
    }
}
