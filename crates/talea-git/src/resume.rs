//! Operazioni in pausa: come proseguono, o si abbandonano.

use talea_core::{PausedOperation, RepositoryLayout};
use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::rewrite::Rewrite;
use crate::runner::ChangingGit;

/// Che cosa fare di un'operazione in pausa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Registra ciò che è stato risolto e va avanti.
    Continue,
    /// Lascia perdere il commit su cui si è fermata e passa al successivo.
    Skip,
    /// Rimette branch, stage e file com'erano prima di cominciare.
    Abort,
}

/// `interruption` vale solo quando si crea un commit solo: finché un hook lavora non è cambiato nulla.
pub async fn resume(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    paused: &PausedOperation,
    step: Step,
    interruption: &CancellationToken,
) -> Result<Rewrite, GitError> {
    let command = command_of(paused);
    let option = match step {
        Step::Continue => "--continue",
        Step::Skip => "--skip",
        Step::Abort => "--abort",
    };
    let is_commit = step == Step::Continue
        && matches!(
            paused,
            PausedOperation::Merge { .. }
                | PausedOperation::CherryPick { .. }
                | PausedOperation::Revert { .. }
        );
    let mut change = git.change(repository, command, [option]);
    if is_commit {
        change = change.interruptible(interruption);
    }
    let answer = change.answer().await?;
    let is_refused = is_commit
        && answer.exit_code == Some(1)
        && !answer.has_conflicts()
        && !answer.has_nothing_to_commit();
    if is_refused {
        return Ok(answer.into_refusal());
    }
    Rewrite::read(answer, command)
}

/// Dimentica un'operazione in pausa senza toccare branch, stage e file.
pub async fn forget_paused(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    paused: &PausedOperation,
) -> Result<(), GitError> {
    let command = command_of(paused);
    git.change(repository, command, ["--quit"]).run().await?;
    Ok(())
}

/// Toglie ciò che un'operazione dimenticata può aver lasciato fra i dati di git, come il messaggio che
/// altrimenti comparirebbe nel prossimo commit. Nello stage non devono esserci conflitti.
pub async fn forget_leftovers(
    git: &ChangingGit,
    repository: &RepositoryLayout,
) -> Result<(), GitError> {
    // Riportare il branch dove si trova già non cambia nulla, tranne questo.
    let change = git.change(repository, "reset", ["--quiet", "--soft", "HEAD"]);
    change.run().await.map(drop)
}

fn command_of(paused: &PausedOperation) -> &'static str {
    match paused {
        PausedOperation::Merge { .. } => "merge",
        PausedOperation::Rebase { .. } => "rebase",
        PausedOperation::CherryPick { .. } => "cherry-pick",
        PausedOperation::Revert { .. } => "revert",
        PausedOperation::ApplyPatches => "am",
    }
}
