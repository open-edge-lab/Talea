//! Ritorno alle modifiche locali di prima, partendo da com'è rimasta la cartella dopo un'operazione.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, OperationError, WorkTreeStatus};
use talea_git::clear_files;

use super::ChangeTurn;
use super::local_work::{ChangedFiles, LocalWork, choose};

/// Come rimettere delle modifiche locali com'erano.
#[derive(Debug, Clone)]
pub struct WorkReturn {
    before: LocalWork,
    after: LocalWork,
    /// File che prima non avevano modifiche, e che l'operazione ha cambiato: rimettendo delle modifiche dove
    /// un file ha preso un altro nome, git le applica a quello nuovo.
    also_changed: Option<(ChosenFiles, LocalWork)>,
}

impl WorkReturn {
    /// Da preparare a operazione finita. `also_changed` sono i file cambiati fuori da `before`.
    pub async fn prepare(
        turn: &ChangeTurn,
        before: LocalWork,
        also_changed: Option<ChosenFiles>,
    ) -> Result<Self, OperationError> {
        let also_changed = match also_changed {
            Some(files) => {
                let after = LocalWork::look(turn, files.clone()).await?;
                Some((files, after))
            }
            None => None,
        };
        Ok(Self {
            after: before.now(turn).await?,
            before,
            also_changed,
        })
    }

    /// File con delle modifiche che vengono da quelle di prima, e che il ritorno sostituisce.
    pub fn derived<'a>(&self, status: &'a WorkTreeStatus) -> BTreeSet<&'a str> {
        let also = self.also_changed.iter().map(|(files, _)| files);
        let known: Vec<_> = also.chain([self.before.files()]).collect();
        let known: BTreeSet<_> = known.iter().flat_map(|files| files.names()).collect();
        let changed = ChangedFiles::of(status).all().into_iter();
        changed.filter(|name| known.contains(name)).collect()
    }

    /// Vero se da allora l'utente non ha cambiato nulla in questi file.
    pub async fn is_possible(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        if let Some((_, after)) = &self.also_changed
            && !after.now(turn).await?.is_between(after, after)
        {
            return Ok(false);
        }
        let now = self.before.now(turn).await?;
        Ok(now.is_between(&self.before, &self.after))
    }

    pub async fn apply(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        if let Some((files, _)) = &self.also_changed {
            clear_files(turn.git(), turn.layout(), files, None).await?;
        }
        self.before.put_back(turn).await
    }

    /// Tutti i file che riscrive.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        let also = self.also_changed.iter().map(|(files, _)| files);
        also.chain([self.before.files()])
            .flat_map(ChosenFiles::names)
    }
}

/// File cambiati adesso, che non lo erano in un altro momento e non sono fra quelli indicati.
pub fn changed_since(
    now: &WorkTreeStatus,
    before: &WorkTreeStatus,
    known: Option<&ChosenFiles>,
) -> Result<Option<ChosenFiles>, OperationError> {
    let known: BTreeSet<_> = known.iter().flat_map(|files| files.names()).collect();
    let before = ChangedFiles::of(before).all();
    let now = ChangedFiles::of(now).all().into_iter();
    choose(now.filter(|name| !before.contains(name) && !known.contains(name)))
}
