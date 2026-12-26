//! Modifiche non in stage, mentre un hook lavora.
//!
//! Alcuni hook, come quelli di `pre-commit`, le tolgono di mezzo per controllare solo ciò che si registra, e
//! le rimettono alla fine. Se vengono interrotti non lo fanno, e l'utente crederebbe di averle perse.

use std::collections::BTreeSet;

use talea_core::{OperationError, WorkTreeStatus};
use talea_git::read_status;

use super::ChangeTurn;
use super::local_work::{LocalWork, Scope, choose};

/// Copia delle modifiche non in stage. Manca se non ce ne sono, o se non può partire nessun hook.
#[derive(Debug)]
pub struct LooseChanges(Option<LocalWork>);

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
        Ok(Self(match files {
            Some(files) => Some(LocalWork::keep(turn, files, Scope::Files).await?),
            None => None,
        }))
    }

    /// Da chiamare se il commit non è stato creato. Tornano solo quelle che non ci sono più: le altre può
    /// averle cambiate ancora l'utente.
    pub async fn put_missing_back(&self, turn: &ChangeTurn) {
        let Some(work) = &self.0 else {
            return;
        };
        let put_back = async {
            let status = read_status(turn.git().reader(), turn.layout()).await?;
            let changed = status.unstaged.iter().map(|file| file.path.as_str());
            let changed: BTreeSet<_> = changed.collect();
            work.put_back_only(turn, |name| !changed.contains(name))
                .await
        };
        if let Err(error) = put_back.await {
            tracing::error!(%error, "a hook took some changes away, and they could not be put back");
        }
    }
}
