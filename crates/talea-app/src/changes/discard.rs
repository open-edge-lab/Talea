//! Rinuncia alle modifiche locali, in modo da poterci ripensare.

mod plan;

use std::collections::BTreeSet;
use std::path::PathBuf;

use talea_core::{ChosenFiles, ErrorCode, OperationError, RepositoryPath};
use talea_git::{
    Purpose, SavedFiles, find_obstructed, read_status, restore_from_stage, restore_last_commit,
    restore_stage, save_stage, unstage_files,
};

use self::plan::DiscardPlan;
use super::ChangeTurn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Oltre questa dimensione i file nuovi restano solo nel cestino: copiarli rallenterebbe tutto e
/// occuperebbe spazio fra i dati di git.
const LARGEST_COPY_BYTES: u64 = 100 * 1024 * 1024;

/// Scarta ciò che non è in stage. I file nuovi finiscono nel cestino.
pub async fn discard_files(turn: &ChangeTurn, files: &ChosenFiles) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    let plan = DiscardPlan::of_files(&status, files)
        .map_err(|name| outdated(format!("{name} has no change to discard")))?;
    let discard = Discard::prepare(turn, &plan).await?;
    let work = async {
        discard.move_to_trash().await?;
        // Un file di cui lo stage conosce solo il nome (`add -N`) resterebbe come eliminato.
        if let Some(announced) = choose(&plan.announced)? {
            unstage_files(git, layout, &announced).await?;
        }
        if let Some(rewritten) = choose(&(&plan.changed | &plan.missing))? {
            restore_from_stage(git, layout, &rewritten).await?;
        }
        Ok(())
    };
    let done: Result<(), OperationError> = work.await;
    if done.is_err() {
        discard.put_back().await;
    }
    done?;
    discard.record(Vec::new()).await
}

/// Riporta tutto all'ultimo commit, stage compreso. I file mai registrati finiscono nel cestino.
pub async fn discard_everything(turn: &ChangeTurn) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    if status.paused.is_some() || !status.conflicted.is_empty() {
        return Err(OperationError::new(
            ErrorCode::OperationPaused,
            "the paused operation must be completed or abandoned first",
        ));
    }
    let discard = Discard::prepare(turn, &DiscardPlan::of_everything(&status)).await?;
    let before = save_stage(git, layout).await?;
    let work = async {
        discard.move_to_trash().await?;
        restore_last_commit(git, layout).await?;
        Ok(save_stage(git, layout).await?)
    };
    let done: Result<_, OperationError> = work.await;
    if done.is_err() {
        discard.put_back().await;
        if let Err(error) = restore_stage(git, layout, before).await {
            tracing::error!(%error, "the stage could not be put back");
        }
    }
    let after = done?;
    let stage = Inverse::RestoreStage { before, after };
    discard.record(vec![stage]).await
}

/// Scarto pronto a partire, con le copie per tornare indietro.
struct Discard<'a> {
    turn: &'a ChangeTurn,
    files: ChosenFiles,
    /// File da mettere nel cestino.
    new: Vec<PathBuf>,
    /// Manca se i file nuovi sono troppo grandi: allora restano solo nel cestino.
    before: Option<SavedFiles>,
}

impl<'a> Discard<'a> {
    async fn prepare(turn: &'a ChangeTurn, plan: &DiscardPlan<'_>) -> Result<Self, OperationError> {
        let layout = turn.layout();
        if let Some(path) = find_obstructed(layout, &parse_all(&plan.missing)?) {
            return Err(OperationError::new(
                ErrorCode::FileObstructed,
                format!("something else is in the place of {path}"),
            ));
        }
        let files =
            choose(&plan.files())?.ok_or_else(|| outdated("there is nothing to discard"))?;
        let new = parse_all(&plan.new)?.into_iter();
        let found = new.filter_map(|path| {
            let path = layout.root().join(path.as_str());
            let found = path.symlink_metadata().ok()?;
            // Una cartella è un altro repository: come fa `git clean`, non si tocca.
            (!found.is_dir()).then_some((path, found.len()))
        });
        let (new, sizes): (Vec<_>, Vec<_>) = found.unzip();
        let before = if sizes.iter().sum::<u64>() <= LARGEST_COPY_BYTES {
            let copy = SavedFiles::read(turn.git(), layout, &files, Purpose::Keep);
            Some(copy.await?)
        } else {
            None
        };
        Ok(Self {
            turn,
            files,
            new,
            before,
        })
    }

    async fn move_to_trash(&self) -> Result<(), OperationError> {
        if self.new.is_empty() {
            return Ok(());
        }
        let root = self.turn.layout().root();
        self.turn.trash().take(root, self.new.clone()).await
    }

    /// Rimette i file com'erano, se lo scarto si è fermato a metà.
    async fn put_back(&self) {
        let Some(before) = &self.before else {
            tracing::warn!("the new files are in the trash: they were too large for a copy");
            return;
        };
        let restored = before.restore(self.turn.git(), self.turn.layout()).await;
        if let Err(error) = restored {
            tracing::error!(%error, "the discarded files could not be put back");
        }
    }

    /// Rende annullabile lo scarto appena fatto. `rest` si esegue dopo aver riscritto i file.
    async fn record(self, rest: Vec<Inverse>) -> Result<(), OperationError> {
        let Some(before) = self.before else {
            return Ok(());
        };
        let label = UndoLabel::Discard {
            files: self.files.iter().count(),
        };
        let (git, layout) = (self.turn.git(), self.turn.layout());
        let files = self.files;
        let after = SavedFiles::read(git, layout, &files, Purpose::Recognise).await?;
        let mut actions = vec![Inverse::RestoreFiles {
            files,
            before,
            after,
        }];
        actions.extend(rest);
        self.turn.journal().record(UndoStep::new(label, actions));
        Ok(())
    }
}

fn choose(names: &BTreeSet<&str>) -> Result<Option<ChosenFiles>, OperationError> {
    Ok(ChosenFiles::try_from(parse_all(names)?).ok())
}

/// I nomi arrivano da git: uno che porta fuori dal repository non è un file da toccare.
fn parse_all(names: &BTreeSet<&str>) -> Result<Vec<RepositoryPath>, OperationError> {
    names
        .iter()
        .map(|name| {
            RepositoryPath::parse(*name)
                .ok_or_else(|| outdated(format!("{name:?} is not a file of the repository")))
        })
        .collect()
}

fn outdated(detail: impl Into<String>) -> OperationError {
    OperationError::new(ErrorCode::FilesChanged, detail)
}
