//! Operazioni in pausa: come proseguono, o si abbandonano.

use talea_core::{Head, PausedOperation, RepositoryLayout};
use tokio_util::sync::CancellationToken;

use crate::discard::is_stage_empty;
use crate::error::GitError;
use crate::rewrite::Rewrite;
use crate::runner::ChangingGit;
use crate::series::Series;

/// Che cosa fare di un'operazione in pausa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Registra ciò che è stato risolto e va avanti.
    Continue,
    /// Lascia perdere il commit su cui si è fermata e passa al successivo.
    Skip,
    /// Lo stesso, in un rebase da cui chi chiama ha già tolto i file di questo commit: `git rebase --skip` riporterebbe
    /// indietro tutta la cartella, qualunque cosa contenga.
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
        Step::Continue | Step::Next => "--continue",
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

/// Torna da dove era partito un rebase fermo a metà. Non sovrascrive nulla: se un file che dovrebbe cambiare è stato
/// modificato, o ce n'è uno nuovo al suo posto, resta tutto dov'è. `git rebase --abort` invece non guarda.
///
/// Per git il rebase è ancora in corso: poi serve [`forget_paused`].
pub async fn leave_rebase(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    start: &Head,
) -> Result<Rewrite, GitError> {
    // `git switch` si rifiuta, finché c'è un rebase.
    const COMMAND: &str = "checkout";
    // Il branch era già di questa cartella: può averlo aperto intanto anche un'altra, e non deve impedire di tornarci.
    let options = [
        "--quiet",
        "--no-overwrite-ignore",
        "--ignore-other-worktrees",
    ];
    let mut arguments: Vec<_> = options.map(str::to_owned).into();
    match start {
        Head::Branch { name, .. } | Head::Unborn { name } => arguments.push(name.clone()),
        Head::Detached { commit } => {
            arguments.extend(["--detach".to_owned(), commit.to_string()]);
        }
    }
    arguments.push("--".to_owned());
    let change = git.change(repository, COMMAND, arguments);
    // Nemmeno abbandonando dal terminale partono.
    Rewrite::read(change.without_hooks().answer().await?, COMMAND)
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
