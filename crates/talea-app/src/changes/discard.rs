//! Rinuncia alle modifiche locali, in modo da poterci ripensare.

mod plan;

use std::collections::BTreeSet;
use std::path::PathBuf;

use talea_core::{ChosenFiles, ErrorCode, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Reach, clear_files, find_obstructed, is_repository, is_work_file, read_status,
    restore_from_stage, unstage_files,
};

use self::plan::DiscardPlan;
use super::ChangeTurn;
use super::attempt::refuse_if_paused;
use super::local_work::{LocalWork, Scope, choose, parse_all};
use super::work_return::WorkReturn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Oltre questa dimensione i file nuovi restano solo nel cestino: copiarli rallenterebbe tutto e
/// occuperebbe spazio fra i dati di git.
const LARGEST_COPY_BYTES: u64 = 100 * 1024 * 1024;

/// Scarta ciò che non è in stage. I file nuovi finiscono nel cestino.
pub async fn discard_files(turn: &ChangeTurn, files: &ChosenFiles) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let files = without_repositories(turn, files)?;
    let status = read_status(git.reader(), layout).await?;
    let plan = DiscardPlan::of_files(&status, &files)
        .map_err(|name| outdated(format!("{name} has no change to discard")))?;
    let discard = Discard::prepare(turn, &plan, Scope::Files).await?;
    let work = async {
        discard.move_to_trash(HasCopy::Yes).await?;
        // Un file di cui lo stage conosce solo il nome (`add -N`) resterebbe come eliminato.
        if let Some(announced) = choose(plan.announced.iter().copied())? {
            unstage_files(git, layout, &announced).await?;
        }
        if let Some(rewritten) = choose(&plan.changed | &plan.missing)? {
            restore_from_stage(git, layout, &rewritten).await?;
        }
        discard.move_to_trash(HasCopy::No).await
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
    let discard = Discard::prepare(turn, &plan, Scope::FilesAndStage(&status)).await?;
    let done = discard.run().await;
    discard.finish(done).await
}

/// Scarto pronto a partire, con le copie per tornare indietro.
pub struct Discard<'a> {
    turn: &'a ChangeTurn,
    files: ChosenFiles,
    /// Fra questi, quelli nuovi: vanno nel cestino.
    new: BTreeSet<RepositoryPath>,
    /// Quelli che git deve riscrivere. Uno tolto dallo stage ma ancora sul disco è anche fra i nuovi.
    rewritten: BTreeSet<RepositoryPath>,
    /// Se quelli nuovi si sono potuti copiare, o sono troppo grandi.
    has_copy: HasCopy,
    /// Copia di tutti gli altri e, se c'è, di quelli nuovi.
    before: Option<LocalWork>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HasCopy {
    Yes,
    No,
}

impl<'a> Discard<'a> {
    /// Scarto di tutto ciò che git conosce: restano i file nuovi mai messi in stage. Niente se non c'è
    /// nulla da scartare.
    pub async fn of_tracked(
        turn: &'a ChangeTurn,
        status: &WorkTreeStatus,
    ) -> Result<Option<Self>, OperationError> {
        let plan = DiscardPlan::of_tracked(status);
        if plan.files().is_empty() {
            return Ok(None);
        }
        // Fino alla fine dell'operazione varrebbe la versione dell'ultimo commit.
        turn.git()
            .beware_of_files(plan.files(), Reach::ManyCommands)?;
        let discard = Self::prepare(turn, &plan, Scope::FilesAndStage(status)).await?;
        Ok(Some(discard))
    }

    /// Vero se il file sta per finire nel cestino, e lascerà libero il suo posto.
    pub fn includes(&self, name: &str) -> bool {
        self.new.iter().any(|path| path.as_str() == name)
    }

    /// Scarta tutto. Se non riesce rimette tutto com'era.
    pub async fn run(&self) -> Result<(), OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        let work = async {
            self.clear_new(HasCopy::Yes).await?;
            if let Some(others) = chosen(&self.rewritten - &self.new) {
                let seen = self.before.as_ref().map(LocalWork::stamps);
                clear_files(git, layout, &others, seen).await?;
            }
            self.clear_new(HasCopy::No).await
        };
        let done = work.await;
        if done.is_err() {
            self.put_back().await;
        }
        done
    }

    pub async fn put_back(&self) {
        if let Some(before) = &self.before
            && let Err(error) = before.put_back_over(self.turn).await
        {
            tracing::error!(%error, "the discarded changes could not be put back");
        }
    }

    /// Come rimettere ciò che è stato scartato. Niente se erano solo file nuovi troppo grandi.
    pub async fn way_back(&self) -> Result<Option<Inverse>, OperationError> {
        let Some(before) = self.before.clone() else {
            return Ok(None);
        };
        let back = WorkReturn::after_git(self.turn, before, None).await?;
        Ok(Some(Inverse::RestoreWork(Box::new(back))))
    }

    async fn prepare(
        turn: &'a ChangeTurn,
        plan: &DiscardPlan<'_>,
        scope: Scope<'_>,
    ) -> Result<Self, OperationError> {
        let layout = turn.layout();
        if let Some(path) = find_obstructed(layout, &parse_all(plan.missing.iter().copied())?) {
            return Err(OperationError::new(
                ErrorCode::FileObstructed,
                format!("something else is in the place of {path}"),
            ));
        }
        let files = choose(plan.files())?.ok_or_else(|| outdated("there is nothing to discard"))?;
        let new: BTreeSet<_> = parse_all(plan.new.iter().copied())?.into_iter().collect();
        let sizes = new.iter().filter_map(|path| {
            let found = layout.root().join(path.as_str()).symlink_metadata();
            found.ok().filter(|_| is_work_file(layout, path))
        });
        let (copied, has_copy) =
            if sizes.map(|found| found.len()).sum::<u64>() <= LARGEST_COPY_BYTES {
                (Some(files.clone()), HasCopy::Yes)
            } else {
                // Quelli nuovi restano nel cestino. Gli altri no: la copia è l'unico modo di riaverli.
                (choose(&plan.files() - &plan.new)?, HasCopy::No)
            };
        let before = match copied {
            Some(copied) => Some(LocalWork::keep(turn, copied, scope).await?),
            None => None,
        };
        Ok(Self {
            turn,
            files,
            new,
            rewritten: parse_all(&plan.changed | &plan.missing)?
                .into_iter()
                .collect(),
            has_copy,
            before,
        })
    }

    /// Mette nel cestino i file nuovi. Quelli senza una copia vanno per ultimi: se poi il
    /// resto non riuscisse, non si potrebbero rimettere al loro posto.
    async fn move_to_trash(&self, moment: HasCopy) -> Result<(), OperationError> {
        let layout = self.turn.layout();
        let mut copies = self.before.iter().map(LocalWork::stamps);
        if moment == HasCopy::Yes && copies.any(|copies| !copies.are_current(layout, &self.files)) {
            return Err(outdated("a file was saved in the meantime"));
        }
        if moment != self.has_copy {
            return Ok(());
        }
        // Una cartella è un altro repository: come fa `git clean`, non si tocca. E ciò che si raggiunge
        // attraverso un collegamento sta altrove: non appartiene a questo.
        let present = self.new.iter().filter(|path| is_work_file(layout, path));
        let present: Vec<PathBuf> = present
            .map(|path| layout.root().join(path.as_str()))
            .collect();
        if !present.is_empty() {
            self.turn.trash().take(layout.root(), present).await?;
        }
        Ok(())
    }

    /// Come [`Self::move_to_trash`], togliendoli anche dallo stage. Quelli che l'ultimo commit contiene tornano com'erano
    /// lì.
    async fn clear_new(&self, moment: HasCopy) -> Result<(), OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        self.move_to_trash(moment).await?;
        if moment != self.has_copy {
            return Ok(());
        }
        if let Some(new) = chosen(self.new.clone()) {
            unstage_files(git, layout, &new).await?;
        }
        if let Some(known) = chosen(&self.new & &self.rewritten) {
            restore_from_stage(git, layout, &known).await?;
        }
        Ok(())
    }

    /// Rende annullabile lo scarto o, se si è fermato a metà, rimette tutto com'era.
    async fn finish(self, done: Result<(), OperationError>) -> Result<(), OperationError> {
        let back = match done {
            Ok(()) => self.way_back().await,
            Err(error) => Err(error),
        };
        let back = match back {
            Ok(back) => back,
            Err(error) => {
                self.put_back().await;
                return Err(error);
            }
        };
        let label = UndoLabel::Discard {
            files: self.files.iter().count(),
        };
        match back {
            Some(back) => self.turn.journal().record(UndoStep::new(label, vec![back])),
            None => {
                tracing::info!(
                    "the new files are too large to be copied: they are only in the trash"
                );
            }
        }
        Ok(())
    }
}

/// Di un altro repository, come un submodule, qui si conosce solo il commit: le sue modifiche si scartano da lì.
/// Insieme ad altri file resta com'è, e continua a comparire nell'elenco.
fn without_repositories(
    turn: &ChangeTurn,
    files: &ChosenFiles,
) -> Result<ChosenFiles, OperationError> {
    let root = turn.layout().root();
    let files = files.iter().filter(|path| !is_repository(root, path));
    let files: Vec<_> = files.cloned().collect();
    ChosenFiles::try_from(files).map_err(|_| {
        let detail = "another repository is in the place of the chosen files";
        OperationError::new(ErrorCode::FileObstructed, detail)
    })
}

fn chosen(files: BTreeSet<RepositoryPath>) -> Option<ChosenFiles> {
    ChosenFiles::try_from(files.into_iter().collect::<Vec<_>>()).ok()
}

fn outdated(detail: impl Into<String>) -> OperationError {
    OperationError::new(ErrorCode::FilesChanged, detail)
}
