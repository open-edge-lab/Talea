//! Abbandono di un'operazione in pausa.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{ErrorCode, Head, OperationError, PausedOperation};
use talea_git::{
    Arrival, GitError, Rewrite, Step, find_overwritten, read_autostashes, read_head, read_paused,
    read_status, restore_from_stage, resume,
};
use tokio_util::sync::CancellationToken;

use super::Suspended;
use super::own_changes::{keep_hidden, recreated, staged_by_user, take_out};
use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, choose};
use crate::changes::parking::{Parked, Reason};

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
    },
    /// L'operazione è ancora in pausa: questi file andrebbero persi.
    Blocked { files: Vec<String> },
}

/// Rimette tutto com'era prima dell'operazione. Le scelte fatte sui conflitti vanno perse, il resto di ciò
/// che l'utente ha fatto nel frattempo no.
pub async fn abandon_paused(
    turn: &ChangeTurn,
    paused: &PausedOperation,
) -> Result<Abandonment, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let suspended = Suspended::read(turn, paused).await?;
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    if let Some(files) = lost_by_rebase(turn, &suspended).await? {
        return Ok(Abandonment::Blocked { files });
    }
    // Prima di spostare qualcosa: se non si può tornare indietro, non deve cambiare nulla.
    beware_of_going_back(turn, &suspended).await?;
    let own = staged_by_user(turn, &suspended.paused, &suspended.status).await?;
    let files = recreated(turn, &suspended.status, own.as_ref());
    if !is_rebase && !files.is_empty() {
        return Ok(Abandonment::Blocked { files });
    }
    let hidden = if is_rebase {
        keep_hidden(turn).await?
    } else {
        None
    };
    let own = match &own {
        Some(files) => Some(take_out(turn, files).await?),
        None => None,
    };
    let aside = if is_rebase {
        put_others_aside(turn).await
    } else {
        Ok(None)
    };
    let aside = match aside {
        Ok(aside) => aside,
        Err(error) => {
            if let Some(own) = &own {
                own.restore(git, layout).await?;
            }
            return Err(error);
        }
    };
    let outcome = abort(turn, &suspended).await;
    if let Some(hidden) = &hidden {
        hidden.try_to_put_back(turn).await;
    }
    if read_paused(git.reader(), layout).await?.is_some() {
        let given_back = match aside {
            Some(aside) => aside.give_back(turn).await,
            None => Ok(()),
        };
        if let Some(own) = &own {
            own.restore(git, layout).await?;
        }
        given_back?;
        return match outcome? {
            Rewrite::Blocked { files } => Ok(Abandonment::Blocked { files }),
            other => Err(OperationError::new(
                ErrorCode::GitCommandFailed,
                format!("git did not abandon the operation: {other:?}"),
            )),
        };
    }
    if let Err(error) = outcome {
        // Non è più in pausa, ed è ciò che conta.
        tracing::warn!(%error, "the operation was abandoned, but git complained");
    }
    turn.journal().forget_conflicts();
    let is_branch_back = match &suspended.start {
        Some(start) => read_head(git.reader(), layout).await? == *start,
        None => true,
    };
    let mut is_work_stashed = false;
    if let Some(parked) = Parked::take_waiting(turn, &suspended.paused).await? {
        is_work_stashed |= is_left(&parked.give_back(turn).await);
    }
    if let Some(aside) = aside {
        let restored = aside.restore(turn).await;
        is_work_stashed |= is_left(&restored);
        is_work_stashed |= restored.is_ok_and(|restored| restored.is_work_stashed);
    }
    Ok(Abandonment::Done {
        is_work_stashed,
        is_branch_back,
    })
}

/// Tornando indietro un rebase riscrive tutto: le modifiche che non ha portato lui aspettano da parte.
async fn put_others_aside(turn: &ChangeTurn) -> Result<Option<Parked>, OperationError> {
    let status = read_status(turn.git().reader(), turn.layout()).await?;
    let staged = status.staged.iter().map(|file| &file.path);
    let of_rebase: BTreeSet<_> = staged
        .chain(status.conflicted.iter().map(|file| &file.path))
        .map(String::as_str)
        .collect();
    let others = &ChangedFiles::of(&status).tracked - &of_rebase;
    let reason = Some(Reason::abandoning());
    Parked::put_aside(turn, &status, choose(others)?, reason).await
}

/// Vero se delle modifiche non sono tornate al loro posto: in quel caso sono nello stash.
fn is_left<T>(outcome: &Result<T, OperationError>) -> bool {
    if let Err(error) = outcome {
        tracing::warn!(%error, "the local changes stay in a stash");
    }
    outcome.is_err()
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

async fn abort(turn: &ChangeTurn, suspended: &Suspended) -> Result<Rewrite, GitError> {
    let (git, layout) = (turn.git(), turn.layout());
    let step = match suspended.status.head {
        // Git non sa tornare a un branch senza commit. Saltare l'unico in corso ha lo stesso effetto.
        Head::Unborn { .. } => Step::Skip,
        _ => Step::Abort,
    };
    let abort = async || {
        let never = CancellationToken::new();
        resume(git, layout, &suspended.paused, step, &never).await
    };
    let first = abort().await;
    let Err(error) = first else {
        return first;
    };
    // Git non torna indietro se un file già unito è stato modificato ancora: anche quelle modifiche fanno
    // parte di ciò a cui si rinuncia.
    let status = read_status(git.reader(), layout).await?;
    let staged: BTreeSet<_> = status.staged.iter().map(|file| &file.path).collect();
    let edited = status.unstaged.iter().map(|file| &file.path);
    let edited = edited.filter(|path| staged.contains(path));
    match choose(edited.map(String::as_str)) {
        Ok(Some(edited)) => {
            restore_from_stage(git, layout, &edited).await?;
            abort().await
        }
        _ => Err(error),
    }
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
