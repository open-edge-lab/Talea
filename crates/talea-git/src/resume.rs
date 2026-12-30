//! Operazioni in pausa: come proseguono, o si abbandonano.

use talea_core::{PausedOperation, RepositoryLayout};
use tokio_util::sync::CancellationToken;

use crate::discard::is_stage_empty;
use crate::error::GitError;
use crate::going_past::{WithheldMessage, forget_stopped};
use crate::merging_by_line::merging_autostash_by_line;
use crate::own_message::register_as_written;
use crate::rewrite::Rewrite;
use crate::runner::ChangingGit;
use crate::series::Series;

/// Che cosa fare di un'operazione in pausa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Registra ciò che è stato risolto e va avanti.
    Continue,
    /// Va avanti in un rebase quando non c'è nulla da registrare.
    Proceed,
    /// Lascia perdere il commit su cui si è fermata e passa al successivo. Fa tutto git, che riporta indietro lo stage
    /// e la cartella, qualunque cosa contengano.
    Skip,
    /// Lo stesso, se chi chiama ha già tolto i file di questo commit: git non ne tocca altri.
    Next,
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
    let command = command_of(paused)?;
    let is_between = matches!(
        paused,
        PausedOperation::CherryPick { commit: None, .. }
            | PausedOperation::Revert { commit: None, .. }
    );
    let option = match step {
        // Fra un commit e l'altro git non sa saltare nulla. Continuando, però, dà il primo per concluso.
        Step::Skip if is_between => "--continue",
        Step::Continue | Step::Proceed | Step::Next => "--continue",
        Step::Skip => "--skip",
        Step::Abort => "--abort",
    };
    let is_registering = step == Step::Continue;
    let is_picking = matches!(
        paused,
        PausedOperation::CherryPick { .. } | PausedOperation::Revert { .. }
    );
    let series = if is_picking {
        Series::read(repository).await?
    } else {
        None
    };
    if step == Step::Next {
        forget_stopped(git, repository, paused).await?;
        if is_picking && series.is_none() {
            return Ok(Rewrite::Done);
        }
    }
    if let Some(series) = &series
        && is_registering
        && is_between
    {
        series.keep_first(git.reader(), repository).await?;
    }
    let is_merge = matches!(paused, PausedOperation::Merge { .. });
    // Di una serie, dopo il primo commit ne arrivano altri: fermarla a metà lascerebbe i file a metà.
    let is_one_commit = is_registering && series.is_none() && (is_merge || is_picking);
    let never = CancellationToken::new();
    let interruption = if is_one_commit { interruption } else { &never };
    if is_registering
        && let Some(answer) = register_as_written(git, repository, paused, interruption).await?
    {
        match answer.exit_code {
            // Se era l'ultimo, git ha già dimenticato tutta la serie.
            Some(0) if is_picking && Series::read(repository).await?.is_none() => {
                return Ok(Rewrite::Done);
            }
            Some(0) => {}
            Some(1) if is_picking => return Ok(answer.into_refusal()),
            _ => return Rewrite::read(answer, "commit"),
        }
    }
    // Gli altri commit di un rebase vanno uniti come vuole il repository. Qui non ce ne sono più.
    let by_line = if is_merge {
        merging_autostash_by_line(git.reader(), repository).await?
    } else {
        Vec::new()
    };
    let change = git
        .change(repository, command, [option])
        .with_settings(&by_line)
        .leaving_nested_alone()
        .following_folders()
        .interruptible(interruption);
    let withheld = match step {
        Step::Proceed | Step::Next => WithheldMessage::take(repository)?,
        _ => None,
    };
    let answer = change.answer().await;
    if let Some(message) = withheld
        && message.settle(git.reader(), repository, paused).await?
        && !is_stage_empty(git.reader(), repository).await
    {
        // Qualcosa è arrivato nello stage proprio adesso. Git lo dice con parole diverse da una versione all'altra.
        return Ok(Rewrite::Blocked { files: Vec::new() });
    }
    let answer = answer?;
    if answer.is_unexplained() && matches!(step, Step::Continue | Step::Proceed) {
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

/// Dimentica un'operazione in pausa senza toccare branch, stage e file.
pub async fn forget_paused(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    paused: &PausedOperation,
) -> Result<(), GitError> {
    let change = git.change(repository, command_of(paused)?, ["--quit"]);
    change.without_stage().run().await?;
    if matches!(paused, PausedOperation::Rebase { .. }) {
        // Questo git lo toglie solo se il rebase finisce, o se lo abbandona lui.
        let arguments = ["--no-deref", "-d", "REBASE_HEAD"];
        let change = git.change(repository, "update-ref", arguments);
        change.without_stage().run().await?;
    }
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

fn command_of(paused: &PausedOperation) -> Result<&'static str, GitError> {
    Ok(match paused {
        PausedOperation::Merge { .. } => "merge",
        PausedOperation::Rebase { .. } => "rebase",
        PausedOperation::CherryPick { .. } => "cherry-pick",
        PausedOperation::Revert { .. } => "revert",
        PausedOperation::ApplyPatches { .. } => "am",
        // Git non ne sa nulla.
        PausedOperation::WorkReturn { stash } => {
            let reason = format!("only Talea can bring back the local changes in {stash}");
            return Err(GitError::Outdated { reason });
        }
    })
}
