//! Rinuncia alle modifiche locali, in modo da poterci ripensare.

mod plan;

use std::path::PathBuf;

use talea_core::{ChosenFiles, ErrorCode, OperationError};
use talea_git::{
    find_obstructed, read_status, restore_from_stage, restore_last_commit, unstage_files,
};

use self::plan::DiscardPlan;
use super::ChangeTurn;
use super::attempt::refuse_if_paused;
use super::local_work::{LocalWork, Scope, choose, parse_all};
use crate::undo::{UndoLabel, UndoStep};

/// Oltre questa dimensione i file nuovi restano solo nel cestino: copiarli rallenterebbe tutto e
/// occuperebbe spazio fra i dati di git.
const LARGEST_COPY_BYTES: u64 = 100 * 1024 * 1024;

/// Scarta ciò che non è in stage. I file nuovi finiscono nel cestino.
pub async fn discard_files(turn: &ChangeTurn, files: &ChosenFiles) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    let plan = DiscardPlan::of_files(&status, files)
        .map_err(|name| outdated(format!("{name} has no change to discard")))?;
    let discard = Discard::prepare(turn, &plan, Scope::Files).await?;
    let work = async {
        discard.move_to_trash().await?;
        // Un file di cui lo stage conosce solo il nome (`add -N`) resterebbe come eliminato.
        if let Some(announced) = choose(plan.announced.iter().copied())? {
            unstage_files(git, layout, &announced).await?;
        }
        if let Some(rewritten) = choose(&plan.changed | &plan.missing)? {
            restore_from_stage(git, layout, &rewritten).await?;
        }
        Ok(())
    };
    let done = work.await;
    discard.finish(done).await
}

/// Riporta tutto all'ultimo commit, stage compreso. I file mai registrati finiscono nel cestino.
pub async fn discard_everything(turn: &ChangeTurn) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    refuse_if_paused(&status)?;
    let plan = DiscardPlan::of_everything(&status);
    let discard = Discard::prepare(turn, &plan, Scope::FilesAndStage).await?;
    let work = async {
        discard.move_to_trash().await?;
        restore_last_commit(git, layout).await?;
        Ok(())
    };
    let done = work.await;
    discard.finish(done).await
}

/// Scarto pronto a partire, con le copie per tornare indietro.
struct Discard<'a> {
    turn: &'a ChangeTurn,
    /// Quanti file riguarda.
    count: usize,
    /// File da mettere nel cestino.
    new: Vec<PathBuf>,
    /// Manca se i file nuovi sono troppo grandi: allora restano solo nel cestino.
    before: Option<LocalWork>,
}

impl<'a> Discard<'a> {
    async fn prepare(
        turn: &'a ChangeTurn,
        plan: &DiscardPlan<'_>,
        scope: Scope,
    ) -> Result<Self, OperationError> {
        let layout = turn.layout();
        if let Some(path) = find_obstructed(layout, &parse_all(plan.missing.iter().copied())?) {
            return Err(OperationError::new(
                ErrorCode::FileObstructed,
                format!("something else is in the place of {path}"),
            ));
        }
        let files = choose(plan.files())?.ok_or_else(|| outdated("there is nothing to discard"))?;
        let new = parse_all(plan.new.iter().copied())?.into_iter();
        let found = new.filter_map(|path| {
            let path = layout.root().join(path.as_str());
            let found = path.symlink_metadata().ok()?;
            // Una cartella è un altro repository: come fa `git clean`, non si tocca.
            (!found.is_dir()).then_some((path, found.len()))
        });
        let (new, sizes): (Vec<_>, Vec<_>) = found.unzip();
        let count = files.iter().count();
        let before = if sizes.iter().sum::<u64>() <= LARGEST_COPY_BYTES {
            Some(LocalWork::keep(turn, files, scope).await?)
        } else {
            None
        };
        Ok(Self {
            turn,
            count,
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

    /// Rende annullabile lo scarto o, se si è fermato a metà, rimette tutto com'era.
    async fn finish(self, done: Result<(), OperationError>) -> Result<(), OperationError> {
        let Some(before) = self.before else {
            tracing::info!("the new files are too large to be copied: they are only in the trash");
            return done;
        };
        if done.is_err() {
            before.put_back(self.turn).await;
            return done;
        }
        let label = UndoLabel::Discard { files: self.count };
        let actions = before.way_back(self.turn).await?;
        self.turn.journal().record(UndoStep::new(label, actions));
        Ok(())
    }
}

fn outdated(detail: impl Into<String>) -> OperationError {
    OperationError::new(ErrorCode::FilesChanged, detail)
}
