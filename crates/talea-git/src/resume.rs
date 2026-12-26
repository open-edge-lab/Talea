//! Operazioni in pausa: come proseguono, o si abbandonano.

use talea_core::{PausedOperation, RepositoryLayout};
use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::rewrite::Rewrite;
use crate::runner::{ChangingGit, Git};
use crate::series::Series;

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

/// Fra le risposte, [`Rewrite::Nothing`] vuol dire che il commit sarebbe vuoto: git aspetta di sapere se
/// saltarlo.
///
/// `interruption` vale solo quando si crea un commit solo: finché un hook lavora non è cambiato nulla.
pub async fn resume(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    paused: &PausedOperation,
    step: Step,
    interruption: &CancellationToken,
) -> Result<Rewrite, GitError> {
    let command = command_of(paused);
    let is_between = matches!(
        paused,
        PausedOperation::CherryPick { commit: None, .. }
            | PausedOperation::Revert { commit: None, .. }
    );
    let option = match step {
        // Fra un commit e l'altro git non sa saltare nulla. Continuando, però, dà il primo per concluso.
        Step::Skip if is_between => "--continue",
        Step::Continue => "--continue",
        Step::Skip => "--skip",
        Step::Abort => "--abort",
    };
    let is_going_on = step == Step::Continue;
    let is_picking = matches!(
        paused,
        PausedOperation::CherryPick { .. } | PausedOperation::Revert { .. }
    );
    let series = if is_picking {
        Series::read(repository).await?
    } else {
        None
    };
    if let Some(series) = &series
        && is_going_on
        && is_between
    {
        series.keep_first(git.reader(), repository).await?;
    }
    let is_merge = matches!(paused, PausedOperation::Merge { .. });
    // Di una serie, dopo il primo commit ne arrivano altri: fermarla a metà lascerebbe i file a metà.
    let is_one_commit = is_going_on && series.is_none() && (is_merge || is_picking);
    let mut change = git
        .change(repository, command, [option])
        .leaving_nested_alone()
        .following_folders();
    if is_one_commit {
        change = change.interruptible(interruption);
    }
    let answer = change.answer().await?;
    if answer.is_unexplained() && is_going_on {
        // Lo dice anche il testo, ma lì può scrivere qualsiasi cosa anche un hook. Un'unione può non
        // cambiare nulla.
        if !is_merge && !is_between && is_stage_empty(git.reader(), repository).await {
            return Ok(Rewrite::Nothing);
        }
        if is_one_commit && answer.exit_code == Some(1) {
            return Ok(answer.into_refusal());
        }
    }
    Rewrite::read(answer, command)
}

/// Vero se un commit non cambierebbe nulla. Falso se non si riesce a saperlo.
pub async fn is_stage_empty(git: &Git, repository: &RepositoryLayout) -> bool {
    let arguments = ["--cached", "--quiet", "HEAD", "--"];
    let reading = git.reading(repository, "diff-index", arguments);
    reading.output().await.is_ok()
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
        PausedOperation::ApplyPatches { .. } => "am",
    }
}
