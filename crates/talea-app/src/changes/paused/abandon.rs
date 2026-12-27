//! Abbandono di un'operazione in pausa.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{CommitId, ErrorCode, Head, OperationError, PausedOperation};
use talea_git::{
    Arrival, GitError, Replayed, Rewrite, StagedFiles, Step, count_own_commits, count_unreachable,
    find_overwritten, read_autostashes, read_head, read_paused, read_status, restore_from_stage,
    resume,
};
use tokio_util::sync::CancellationToken;

use super::Suspended;
use super::announced::without_announced;
use super::own_changes::{
    OwnChanges, changed_twice, keep_hidden, only_staged, recreated, take_out,
};
use super::stale_files::replace_abandoned_files;
use crate::changes::ChangeTurn;
use crate::changes::local_work::{ChangedFiles, choose};
use crate::changes::parking::{Parked, Reason};
use crate::undo::{Inverse, UndoLabel, UndoStep};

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
    without_announced(turn, paused, async |suspended| {
        abandon(turn, suspended).await
    })
    .await
}

async fn abandon(turn: &ChangeTurn, suspended: Suspended) -> Result<Abandonment, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    if let Some(files) = lost_by_rebase(turn, &suspended).await? {
        return Ok(Abandonment::Blocked { files });
    }
    // Prima di spostare qualcosa: se non si può tornare indietro, non deve cambiare nulla.
    beware_of_going_back(turn, &suspended).await?;
    let own = OwnChanges::read(turn, &suspended.paused, &suspended.status).await?;
    let mut files = recreated(turn, &suspended.status, &own);
    if matches!(suspended.status.head, Head::Unborn { .. }) {
        // Senza un commit non si sa che cosa fosse dell'operazione: ciò che è cambiato dopo si perderebbe.
        files.extend(changed_twice(&suspended.status));
    }
    if !is_rebase && !files.is_empty() {
        return Ok(Abandonment::Blocked { files });
    }
    let own_commits = OwnCommits::read(turn, &suspended).await;
    let hidden = if is_rebase {
        keep_hidden(turn).await?
    } else {
        None
    };
    // In stage c'è la versione dell'operazione: tolta quella, nella cartella resta ciò che ha scritto l'utente.
    let edited = take_out(turn, own.edited.as_ref()).await?;
    let others = if is_rebase {
        let aside = put_others_aside(turn, &own).await;
        aside.map(|aside| (StagedFiles::default(), aside))
    } else {
        let staged = take_out(turn, own.staged.as_ref()).await;
        staged.map(|staged| (staged, None))
    };
    let (staged, aside) = match others {
        Ok(others) => others,
        Err(error) => {
            // Concludendo l'operazione, nel commit mancherebbe ciò che ha portato in questi file.
            edited.restore(git, layout).await?;
            return Err(error);
        }
    };
    let outcome = abort(turn, &suspended).await;
    if let Some(hidden) = &hidden {
        hidden.try_to_put_back(turn).await;
    }
    // Queste versioni sono dell'utente, e tornano in stage in ogni caso.
    staged.restore(git, layout).await?;
    if read_paused(git.reader(), layout).await?.is_some() {
        let given_back = match aside {
            Some(aside) => aside.give_back(turn).await,
            None => Ok(()),
        };
        edited.restore(git, layout).await?;
        if outcome.is_err() {
            replace_abandoned_files(turn, &suspended).await?;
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
        stray_commits: match own_commits {
            Some(own_commits) => own_commits.leave(turn).await,
            None => 0,
        },
    })
}

/// Commit creati dall'utente fra un passo e l'altro di un rebase: abbandonandolo non sono più in nessun branch.
struct OwnCommits {
    /// Manca se non si sa: gli elenchi del rebase può averli scritti chiunque.
    count: Option<u64>,
    start: Head,
    /// Dove si trovano.
    last: CommitId,
}

impl OwnCommits {
    /// Niente se non ce ne sono. Non sapere quanti sono non impedisce di abbandonare.
    async fn read(turn: &ChangeTurn, suspended: &Suspended) -> Option<Self> {
        let PausedOperation::Rebase { onto, .. } = suspended.paused else {
            return None;
        };
        let start = suspended.start.clone()?;
        let last = suspended.status.head.commit()?;
        let replayed = Replayed {
            start: start.commit()?,
            onto,
            head: last,
        };
        let count = count_own_commits(turn.git().reader(), turn.layout(), replayed).await;
        if let Err(error) = &count {
            tracing::warn!(%error, "the commits created during a rebase are unknown");
        }
        let count = count.ok();
        (count != Some(0)).then_some(Self { count, start, last })
    }

    /// Se non sono anche altrove, Annulla ci può tornare.
    async fn leave(self, turn: &ChangeTurn) -> u64 {
        let Self { count, start, last } = self;
        let unreachable = count_unreachable(turn.git().reader(), turn.layout(), last).await;
        if matches!(unreachable, Ok(0)) {
            return 0;
        }
        let label = UndoLabel::switched_to(&start);
        let back = Inverse::GoBack {
            from: start,
            to: Head::Detached { commit: last },
        };
        turn.journal().record(UndoStep::new(label, vec![back]));
        // Nel dubbio contano anche quelli copiati da git: l'avviso deve esserci.
        count.or(unreachable.ok()).unwrap_or(1)
    }
}

/// Tornando indietro un rebase riscrive tutto: le modifiche che non ha portato lui aspettano da parte.
async fn put_others_aside(
    turn: &ChangeTurn,
    own: &OwnChanges,
) -> Result<Option<Parked>, OperationError> {
    let status = read_status(turn.git().reader(), turn.layout()).await?;
    let of_rebase = only_staged(&status);
    let of_rebase = ChangedFiles::of(&of_rebase).tracked;
    let mut others = &ChangedFiles::of(&status).tracked - &of_rebase;
    others.extend(own.names());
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
