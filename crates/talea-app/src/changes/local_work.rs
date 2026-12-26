//! Modifiche locali com'erano prima di un'operazione, per poterle rimettere a posto.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ChosenFiles, ErrorCode, OperationError, RepositoryPath, WorkTreeStatus,
};
use talea_git::{Purpose, SavedFiles, SavedStage, picture_stage, restore_stage, save_stage};

use super::ChangeTurn;
use crate::undo::Inverse;

/// Copia esatta di alcuni file di lavoro e, se serve, dello stage.
#[derive(Debug)]
pub struct LocalWork {
    files: ChosenFiles,
    contents: SavedFiles,
    stage: Option<SavedStage>,
}

/// Che cosa cambierà l'operazione.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Files,
    FilesAndStage,
}

impl LocalWork {
    pub async fn keep(
        turn: &ChangeTurn,
        files: ChosenFiles,
        scope: Scope,
    ) -> Result<Self, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let contents = SavedFiles::read(git, layout, &files, Purpose::Keep).await?;
        let stage = match scope {
            Scope::Files => None,
            Scope::FilesAndStage => Some(save_stage(git, layout).await?),
        };
        Ok(Self {
            files,
            contents,
            stage,
        })
    }

    pub fn files(&self) -> &ChosenFiles {
        &self.files
    }

    /// Rimette tutto com'era dopo un'operazione non riuscita. All'utente interessa perché non è riuscita:
    /// un altro errore qui finisce solo nei log.
    pub async fn put_back(&self, turn: &ChangeTurn) {
        let (git, layout) = (turn.git(), turn.layout());
        if let Err(error) = self.contents.restore(git, layout).await {
            tracing::error!(%error, "the local changes could not be put back");
        }
        if let Some(stage) = self.stage
            && let Err(error) = restore_stage(git, layout, stage).await
        {
            tracing::error!(%error, "the stage could not be put back");
        }
    }

    /// Come tornare qui, partendo da com'è rimasta la cartella dopo l'operazione.
    pub async fn way_back(self, turn: &ChangeTurn) -> Result<Vec<Inverse>, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let after = SavedFiles::read(git, layout, &self.files, Purpose::Recognise).await?;
        let mut actions = vec![Inverse::RestoreFiles {
            files: self.files,
            before: self.contents,
            after,
        }];
        if let Some(before) = self.stage {
            let after = picture_stage(git, layout).await?;
            actions.push(Inverse::RestoreStage { before, after });
        }
        Ok(actions)
    }
}

/// Nomi di tutti i file con modifiche locali, compresi quelli che avevano prima. Non le cartelle che sono
/// a loro volta dei repository.
pub fn changed_files(status: &WorkTreeStatus) -> BTreeSet<&str> {
    let changes = status.staged.iter().chain(&status.unstaged);
    let names = changes.flat_map(|file| {
        let previous = match &file.change {
            ChangeKind::Renamed { from } => Some(from.as_str()),
            _ => None,
        };
        previous.into_iter().chain([file.path.as_str()])
    });
    let new = status.untracked.iter().map(String::as_str);
    names
        .chain(new.filter(|name| !name.ends_with('/')))
        .collect()
}

/// Niente se non ci sono nomi.
pub fn choose<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Result<Option<ChosenFiles>, OperationError> {
    Ok(ChosenFiles::try_from(parse_all(names)?).ok())
}

/// I nomi arrivano da git: uno che porta fuori dal repository non è un file da toccare.
pub fn parse_all<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<RepositoryPath>, OperationError> {
    let names = names.into_iter();
    names
        .map(|name| {
            RepositoryPath::parse(name).ok_or_else(|| {
                let detail = format!("{name:?} is not a file of the repository");
                OperationError::new(ErrorCode::FilesChanged, detail)
            })
        })
        .collect()
}
