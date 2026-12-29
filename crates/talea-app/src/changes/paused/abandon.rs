//! Abbandono di un'operazione in pausa.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{Head, OperationError, PausedOperation};
use talea_git::{Arrival, find_overwritten, has_registered_there, read_autostashes, read_paused};

use super::announced::without_announced;
use super::choices::{forget_choices, keep_choices};
use super::going_back::{forget_rebase, go_back};
use super::never_started::has_left;
use super::own_changes::{OwnChanges, recreated};
use super::suspended::Suspended;
use super::unborn::at_risk_without_commits;
use super::way::{Way, is_in_place};
use crate::changes::ChangeTurn;
use crate::changes::local_work::ChangedFiles;
use crate::changes::returning::abandon_return;

/// Com'è andato l'abbandono di un'operazione in pausa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Abandonment {
    Done {
        /// Vero se delle modifiche locali, messe da parte, sono rimaste in uno stash.
        is_work_stashed: bool,
        /// Falso se durante la pausa sono stati creati dei commit: git li lascia dove sono.
        is_branch_back: bool,
        /// Commit creati dall'utente fra un passo e l'altro di un rebase, e che non sono in nessun branch.
        stray_commits: u64,
        /// Vero se ciò che l'utente ha scritto per risolvere i conflitti è ora in uno stash.
        are_choices_stashed: bool,
        /// File rimasti com'erano durante l'operazione, perché li tiene aperti un altro programma: sembrano modificati.
        files_left_behind: Vec<String>,
        /// File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
        kept_in_trash: Vec<String>,
    },
    /// L'operazione è ancora in pausa: questi file andrebbero persi.
    Blocked { files: Vec<String> },
}

/// Rimette tutto com'era prima dell'operazione. Ciò che l'utente ha scritto nei file in conflitto resta in uno stash,
/// il resto di ciò che ha fatto nel frattempo al suo posto.
pub async fn abandon_paused(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<Abandonment, OperationError> {
    if let PausedOperation::WorkReturn { stash } = paused {
        // Raro, e molto più grande del resto.
        return Box::pin(abandon_return(turn, *stash)).await;
    }
    without_announced(turn, paused, async |suspended| {
        abandon(turn, suspended).await
    })
    .await
}

async fn abandon(turn: &ChangeTurn, suspended: Suspended) -> Result<Abandonment, OperationError> {
    if has_left(&suspended) {
        return forget_rebase(turn, &suspended).await;
    }
    // Prima di guardare che cosa contengono i suoi file: ciò che l'utente salva da qui in poi si nota.
    let seen = suspended.stamps(turn)?;
    if let Some(files) = lost_by_rebase(turn, &suspended).await? {
        return Ok(Abandonment::Blocked { files });
    }
    // Prima di spostare qualcosa: se non si può tornare indietro, non deve cambiare nulla.
    beware_of_going_back(turn, &suspended).await?;
    let own = OwnChanges::read(turn, &suspended.paused, &suspended.status).await?;
    let at_risk = at_risk_without_commits(turn, &suspended).await?;
    if !at_risk.is_empty() {
        let files = at_risk.into_iter().collect();
        return Ok(Abandonment::Blocked { files });
    }
    let files = recreated(turn, &suspended.status, &own);
    if !files.is_empty() && !can_stay(turn, &suspended, &files).await? {
        return Ok(Abandonment::Blocked { files });
    }
    let way = Way::find(turn, &suspended, !files.is_empty()).await?;
    let choices = keep_choices(turn, &suspended).await?;
    let outcome = go_back(turn, &suspended, way, &own, &files, seen).await;
    let Some(stash) = choices else {
        return outcome;
    };
    let is_paused = read_paused(turn.git().reader(), turn.layout()).await?;
    if is_paused.is_some() {
        forget_choices(turn, stash).await;
        return outcome;
    }
    let mut outcome = outcome?;
    if let Abandonment::Done {
        are_choices_stashed,
        ..
    } = &mut outcome
    {
        *are_choices_stashed = true;
    }
    Ok(outcome)
}

/// Vero se i file che l'utente ha riscritto, dopo che l'operazione li aveva eliminati, possono restare dove sono. Git
/// li lascia lì solo abbandonando un rebase, se dove si torna non ci sono, e riporta il branch da dove era partito: nel
/// frattempo non deve averlo spostato nessuno.
async fn can_stay(
    turn: &ChangeTurn,
    suspended: &Suspended,
    files: &[String],
) -> Result<bool, OperationError> {
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    let start = suspended.start.as_ref().filter(|_| is_rebase);
    let Some((start, commit)) = start.and_then(|start| Some((start, start.commit()?))) else {
        return Ok(false);
    };
    let is_there = has_registered_there(turn.git().reader(), turn.layout(), commit, files).await?;
    Ok(!is_there && is_in_place(turn, start).await?)
}

/// Tornano i file di prima dell'operazione. Può averla cominciata chi ha preparato il repository, e allora non
/// li ha ancora visti nessuno.
async fn beware_of_going_back(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let start = suspended.start.as_ref().and_then(Head::commit);
    let start = start.map_or(Arrival::Unknown, |start| Arrival::Whole {
        commit: start.to_string(),
    });
    let changed = ChangedFiles::of(&suspended.status).all();
    let changed = Arrival::Files {
        names: changed.into_iter().map(str::to_owned).collect(),
    };
    let mut arrivals = read_autostashes(git.reader(), layout).await;
    arrivals.extend([start, changed]);
    turn.beware_of(&arrivals).await
}

/// File che non stanno in nessun commit, e che un rebase abbandonato sovrascriverebbe in silenzio tornando a
/// dov'era partito.
async fn lost_by_rebase(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<Option<Vec<String>>, OperationError> {
    let start = suspended.start.as_ref().and_then(Head::commit);
    let Some(start) = start.filter(|_| matches!(suspended.paused, PausedOperation::Rebase { .. }))
    else {
        return Ok(None);
    };
    let arrivals = [Arrival::Whole {
        commit: start.to_string(),
    }];
    let mut lost = find_overwritten(turn.git().reader(), turn.layout(), &arrivals).await?;
    // Ciò che è in stage o in conflitto lo ha portato il rebase.
    let known = ChangedFiles::of(&suspended.status).tracked;
    lost.retain(|name| !known.contains(name.as_str()));
    Ok((!lost.is_empty()).then_some(lost))
}
