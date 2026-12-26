//! Modifiche non in stage, mentre un hook lavora.
//!
//! Alcuni hook, come quelli di `pre-commit`, le tolgono di mezzo per controllare solo ciò che si registra, e
//! le rimettono alla fine. Se vengono interrotti non lo fanno, e l'utente crederebbe di averle perse.

use std::collections::BTreeSet;

use talea_core::{ChangeKind, OperationError, WorkTreeStatus};
use talea_git::{StagedFiles, Stamps, read_status};

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope, choose};

/// Copia delle modifiche non in stage. Manca se non ce ne sono, o se non può partire nessun hook.
#[derive(Debug)]
pub struct LooseChanges(Option<Loose>);

#[derive(Debug)]
struct Loose {
    work: LocalWork,
    /// Ciò che lo stage conteneva degli stessi file.
    staged: StagedFiles,
}

impl LooseChanges {
    pub async fn keep(turn: &ChangeTurn) -> Result<Self, OperationError> {
        if !turn.git().may_run_hooks() {
            return Ok(Self(None));
        }
        let status = read_status(turn.git().reader(), turn.layout()).await?;
        Self::keep_known(turn, &status).await
    }

    /// Come [`Self::keep`], quando lo stato è già noto.
    pub async fn keep_known(
        turn: &ChangeTurn,
        status: &WorkTreeStatus,
    ) -> Result<Self, OperationError> {
        let names = status.unstaged.iter().map(|file| file.path.as_str());
        let files = choose(names.filter(|_| turn.git().may_run_hooks()))?;
        let Some(files) = files else {
            return Ok(Self(None));
        };
        let staged = StagedFiles::read(turn.git().reader(), turn.layout(), &files).await?;
        let work = LocalWork::keep(turn, files, Scope::Files).await?;
        Ok(Self(Some(Loose { work, staged })))
    }

    /// Da chiamare se il commit non è stato creato. Tornano solo dove il file contiene ciò che era in stage allora:
    /// le altre può averle cambiate ancora l'utente, o messe in stage.
    pub async fn put_missing_back(&self, turn: &ChangeTurn) {
        let Some(Loose { work, staged }) = &self.0 else {
            return;
        };
        let (git, layout) = (turn.git().reader(), turn.layout());
        let put_back = async {
            let seen = Stamps::of(layout, work.files().iter());
            let status = read_status(git, layout).await?;
            // Dove il file manca non c'è nulla da perdere.
            let changed = status.unstaged.iter();
            let changed = changed.filter(|file| file.change != ChangeKind::Deleted);
            let changed: BTreeSet<_> = changed.map(|file| file.path.as_str()).collect();
            let now = StagedFiles::read(git, layout, work.files()).await?;
            let missing = work
                .files()
                .iter()
                .filter(|path| !changed.contains(path.as_str()) && now.is_same_for(path, staged));
            work.put_these_back(turn, missing, &seen).await
        };
        if let Err(error) = put_back.await {
            tracing::error!(%error, "a hook took some changes away, and they could not be put back");
        }
    }
}
