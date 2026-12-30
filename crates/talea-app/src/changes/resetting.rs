//! Ritorno del branch corrente a un altro commit.

use std::collections::BTreeSet;

use talea_core::{CommitId, ErrorCode, Head, OperationError, ReferenceName};
use talea_git::{
    Arrival, Destination, HeadMover, Rewrite, SavedStage, find_overwritten, picture_stage,
    read_difference, read_head, read_status, reset_branch, save_stage, switch,
};

use super::ChangeTurn;
use super::attempt::{Plan, attempt, refuse_if_paused};
use super::discard::Discard;
use super::hidden::refuse_hidden;
use super::movers::has_just_reset;
use super::moving::record_step;
use super::obstacles::still_in_the_way;
use super::unregistered::telling_of_copies;
use crate::undo::{Inverse, UndoLabel, UndoStep, short};

/// Riporta il branch a un commit. I file restano come sono: ciò che stava nei commit successivi torna fra
/// le modifiche locali.
pub async fn reset_to(turn: &ChangeTurn, commit: CommitId) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let before = read_status(git.reader(), layout).await?;
    refuse_if_paused(&before)?;
    let stage = match before.head.commit() {
        Some(commit) if before.staged.is_empty() => SavedStage::of_commit(commit),
        _ => save_stage(git, layout).await?,
    };
    let plan = Plan {
        arrivals: &[],
        rewritten: None,
        mover: &HeadMover::Reset,
    };
    let moving = async {
        let moved = reset_branch(git, layout, commit).await;
        moved.map(|()| Rewrite::Done)
    };
    attempt(turn, &before, plan, moving).await?;
    if !has_just_reset(turn, &before.head, commit).await {
        return Ok(());
    }
    let actions = vec![
        // Prima lo stage: spostare il branch non può fermarsi a metà.
        Inverse::RestoreStage {
            before: stage,
            after: picture_stage(git, layout).await?,
        },
        Inverse::MoveHead {
            from: before.head.moved_to(commit),
            to: before.head.commit(),
            was_stage_empty: false,
        },
    ];
    let label = UndoLabel::Reset { to: short(commit) };
    turn.journal().record(UndoStep::new(label, actions));
    Ok(())
}

/// Riporta il branch a un commit e rinuncia alle modifiche locali. Restano solo i file nuovi che non sono
/// mai stati in stage, come fa git. Restituisce i file di cui la versione di prima è nel cestino.
pub async fn reset_to_and_discard(
    turn: &ChangeTurn,
    commit: CommitId,
) -> Result<Vec<String>, OperationError> {
    // In un'allocazione a sé: è grande.
    telling_of_copies(turn, Box::pin(reset_and_discard(turn, commit))).await?;
    Ok(turn.kept_in_trash().take().await)
}

async fn reset_and_discard(turn: &ChangeTurn, commit: CommitId) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let before = read_status(git.reader(), layout).await?;
    refuse_if_paused(&before)?;
    let discard = Discard::of_tracked(turn, &before).await?;
    let arrivals = [Arrival::Whole {
        commit: commit.to_string(),
    }];
    // Prima di scartare: se un file nuovo è d'intralcio non deve cambiare nulla.
    let in_the_way = find_overwritten(git.reader(), layout, &arrivals).await?;
    let is_staying = |name: &String| discard.as_ref().is_none_or(|it| !it.includes(name));
    let in_the_way: Vec<_> = in_the_way.into_iter().filter(is_staying).collect();
    if !in_the_way.is_empty() {
        return Err(still_in_the_way(&in_the_way));
    }
    if let Some(discard) = &discard {
        discard.run().await?;
    }
    let clean = read_status(git.reader(), layout).await?;
    let name = match &before.head {
        Head::Branch { name, .. } => ReferenceName::parse(name.as_str()),
        _ => None,
    };
    let destination = match &name {
        Some(name) => Destination::Moved { name, commit },
        None => Destination::Commit(commit),
    };
    let moving = switch(git, layout, destination);
    let plan = Plan {
        arrivals: &arrivals,
        rewritten: None,
        mover: &HeadMover::Reset,
    };
    // Mentre si scartava qualcuno può aver creato un commit: riportando indietro il branch resterebbe fuori.
    let moved = if clean.head == before.head {
        attempt(turn, &clean, plan, moving).await
    } else {
        let detail = "the branch moved while the changes were being discarded";
        Err(OperationError::new(ErrorCode::FilesChanged, detail))
    };
    let refusal = match moved {
        Ok(Rewrite::Done) => None,
        Ok(Rewrite::Blocked { files }) => {
            let hidden = refuse_hidden(turn, &files).await.err();
            Some(hidden.unwrap_or_else(|| still_in_the_way(&files)))
        }
        Ok(_) => Some(still_in_the_way(&[])),
        Err(error) => Some(error),
    };
    if let Some(refusal) = refusal {
        if let Some(discard) = &discard {
            // Adesso, e non prima: un commit può essere arrivato all'ultimo momento.
            let now = read_head(git.reader(), layout).await.unwrap_or(clean.head);
            let newer = read_newer(turn, &before.head, &now).await;
            return Err(discard.put_back_except(refusal, &newer, |_| true).await);
        }
        return Err(refusal);
    }
    if !has_just_reset(turn, &before.head, commit).await {
        return Ok(());
    }
    let mut actions = vec![Inverse::GoBack {
        from: before.head.moved_to(commit),
        to: before.head.clone(),
    }];
    if let Some(discard) = discard {
        actions.extend(discard.way_back().await?);
    }
    let label = UndoLabel::Reset { to: short(commit) };
    record_step(turn, label, actions);
    Ok(())
}

/// File che un commit creato intanto ha cambiato: ciò che contengono adesso l'utente lo ha scritto dopo.
async fn read_newer(turn: &ChangeTurn, before: &Head, now: &Head) -> BTreeSet<String> {
    let (Some(from), Some(to)) = (before.commit(), now.commit()) else {
        return BTreeSet::new();
    };
    // Quasi sempre.
    if from == to {
        return BTreeSet::new();
    }
    let changed = read_difference(turn.git().reader(), turn.layout(), from, to).await;
    changed.unwrap_or_else(|error| {
        tracing::warn!(%error, "the files of a new commit are not known");
        BTreeSet::new()
    })
}
