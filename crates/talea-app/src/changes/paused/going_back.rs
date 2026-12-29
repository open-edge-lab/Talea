//! Il ritorno a prima di un'operazione in pausa: che cosa si mette da parte, e che cosa torna alla fine.

use talea_core::{ErrorCode, Head, OperationError, PausedOperation};
use talea_git::{
    Arrival, Rewrite, StagedFiles, Stamps, end_abandoning, forget_paused, list_stashes,
    read_autostashes, read_head, read_paused, read_status,
};

use super::abandon::Abandonment;
use super::own_changes::{OwnChanges, only_staged, take_out};
use super::own_commits::OwnCommits;
use super::retreat::Retreat;
use super::suspended::Suspended;
use super::way::Way;
use crate::changes::ChangeTurn;
use crate::changes::conflicts::forget_conflicts;
use crate::changes::hidden::{keep_hidden, refuse_hidden};
use crate::changes::local_work::{ChangedFiles, choose};
use crate::changes::parking::{Parked, Reason, Restored};
use crate::changes::unregistered::Fate;

pub async fn go_back(
    turn: &ChangeTurn,
    suspended: &Suspended,
    way: Way,
    own: &OwnChanges,
    recreated: &[String],
    seen: Stamps,
) -> Result<Abandonment, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let is_rebase = matches!(suspended.paused, PausedOperation::Rebase { .. });
    let own_commits = OwnCommits::read(turn, suspended).await;
    let autostashes = read_autostashes(git.reader(), layout).await;
    let hidden = if is_rebase {
        keep_hidden(turn).await?
    } else {
        None
    };
    // In stage c'è la versione dell'operazione: tolta quella, nella cartella resta ciò che ha scritto l'utente.
    let edited = take_out(turn, own.edited.as_ref()).await?;
    let others = if is_rebase {
        let aside = put_others_aside(turn, own).await;
        aside.map(|aside| (StagedFiles::default(), aside))
    } else if matches!(way, Way::Forget) {
        // Nessuno le tocca. Fuori dallo stage, se Talea si chiudesse, andrebbero perse.
        Ok((StagedFiles::default(), None))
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
    let start = suspended.start.as_ref().and_then(Head::commit);
    // In un rebase aspettano da parte anche queste.
    let in_place = own.names().filter(|_| !is_rebase);
    let (retreat, outcome) =
        match Retreat::prepare(turn, suspended, start, in_place, recreated, seen).await {
            Ok(retreat) => {
                let outcome = retreat.abandon(turn, suspended, way).await;
                (Some(retreat), outcome)
            }
            Err(error) => (None, Err(error)),
        };
    if let Some(hidden) = &hidden {
        hidden.try_to_put_back(turn).await;
    }
    // Queste versioni sono dell'utente, e tornano in stage in ogni caso.
    let staged = staged.restore(git, layout).await;
    if read_paused(git.reader(), layout).await?.is_some() {
        let staged = staged.and(edited.restore(git, layout).await);
        if let Some(retreat) = &retreat {
            retreat.make_up(turn).await;
        }
        // Per ultime: sopra ai file che git ha lasciato a metà le modifiche non starebbero.
        if let Some(aside) = aside {
            aside.give_back(turn).await?;
        }
        staged?;
        return match outcome? {
            Rewrite::Blocked { files } => {
                refuse_hidden(turn, &files).await?;
                Ok(Abandonment::Blocked { files })
            }
            other => Err(OperationError::new(
                ErrorCode::GitCommandFailed,
                format!("git did not abandon the operation: {other:?}"),
            )),
        };
    }
    staged?;
    let left_behind = match (&retreat, &outcome) {
        (Some(retreat), Ok(rewrite)) if *rewrite != Rewrite::Done => {
            retreat.replace_left_behind(turn).await
        }
        _ => Vec::new(),
    };
    if let Err(error) = outcome {
        // Non è più in pausa, ed è ciò che conta.
        tracing::warn!(%error, "the operation was abandoned, but git complained");
    }
    let mut is_work_stashed = are_still_stashed(turn, &autostashes).await?;
    is_work_stashed |= bring_back_waiting(turn, suspended).await?;
    if let Some(aside) = aside {
        let surroundings = aside.look_around(turn).await;
        let restored = aside.restore(turn, surroundings).await;
        is_work_stashed |= is_left(&restored);
        is_work_stashed |= matches!(restored, Ok(Restored::Stashed { .. }));
    }
    let own_commits = OwnCommits::created_meanwhile(turn, suspended)
        .await
        .or(own_commits);
    let mut abandonment = conclude(turn, suspended, is_work_stashed, own_commits).await?;
    if let Abandonment::Done {
        files_left_behind, ..
    } = &mut abandonment
    {
        *files_left_behind = left_behind;
    }
    Ok(abandonment)
}

/// Da un rebase si è già usciti, tornando a un branch: dal terminale, o perché Talea si è chiusa mentre lo abbandonava.
/// Ciò che c'è nella cartella, e i commit creati da allora, non sono suoi: resta solo da dimenticarlo.
/// `git rebase --abort` riporterebbe indietro il branch.
pub async fn forget_rebase(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<Abandonment, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let autostashes = read_autostashes(git.reader(), layout).await;
    forget_paused(git, layout, &suspended.paused).await?;
    let mut is_work_stashed = are_still_stashed(turn, &autostashes).await?;
    // Su un altro branch non c'entrano: si potranno riprendere da lì.
    if suspended.start.as_ref().map(branch_of) == Some(branch_of(&suspended.status.head)) {
        is_work_stashed |= bring_back_waiting(turn, suspended).await?;
    }
    conclude(turn, suspended, is_work_stashed, None).await
}

async fn conclude(
    turn: &ChangeTurn,
    suspended: &Suspended,
    is_work_stashed: bool,
    own_commits: Option<OwnCommits>,
) -> Result<Abandonment, OperationError> {
    forget_conflicts(turn);
    end_abandoning(turn.layout());
    let is_branch_back = match &suspended.start {
        Some(start) => read_head(turn.git().reader(), turn.layout()).await? == *start,
        None => true,
    };
    Ok(Abandonment::Done {
        is_work_stashed,
        is_branch_back,
        stray_commits: match own_commits {
            Some(own_commits) => own_commits.leave(turn).await,
            None => 0,
        },
        are_choices_stashed: false,
        files_left_behind: Vec::new(),
        kept_in_trash: turn.kept_in_trash().take().await,
    })
}

/// Le modifiche messe da parte all'inizio tornano al loro posto. Vero se sono rimaste nel loro stash.
async fn bring_back_waiting(
    turn: &ChangeTurn,
    suspended: &Suspended,
) -> Result<bool, OperationError> {
    let parked = Parked::take_waiting(turn, &suspended.paused).await?;
    Ok(match parked {
        Some(parked) => is_left(&parked.give_back(turn).await),
        None => false,
    })
}

/// Vero se fra gli stash c'è ora qualcosa che git doveva rimettere, e che non stava sopra ai file.
async fn are_still_stashed(
    turn: &ChangeTurn,
    autostashes: &[Arrival],
) -> Result<bool, OperationError> {
    if autostashes.is_empty() {
        return Ok(false);
    }
    let stashes = list_stashes(turn.git().reader(), turn.layout()).await?;
    let is_there = |arrival: &Arrival| match arrival {
        Arrival::Stash { stash } => stashes.contains(stash),
        _ => false,
    };
    Ok(autostashes.iter().any(is_there))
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
    // Un'altra versione di questi file non arriva.
    let fate = Fate::Returning { arrivals: &[] };
    Parked::put_aside(turn, &status, choose(others)?, reason, fate).await
}

/// Vero se delle modifiche non sono tornate al loro posto: in quel caso sono nello stash.
fn is_left<T>(outcome: &Result<T, OperationError>) -> bool {
    if let Err(error) = outcome {
        tracing::warn!(%error, "the local changes stay in a stash");
    }
    outcome.is_err()
}

fn branch_of(head: &Head) -> Option<&str> {
    match head {
        Head::Branch { name, .. } | Head::Unborn { name } => Some(name),
        Head::Detached { .. } => None,
    }
}
