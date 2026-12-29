//! Branch: creazione, passaggio dall'uno all'altro, nome ed eliminazione.

use std::future::ready;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{AnyBranch, CommitId, ErrorCode, Head, OperationError, ReferenceName};
use talea_git::{
    Arrival, Destination, GitError, HeadMover, NamedReference, count_only_in_branch,
    count_unreachable, read_branch_settings, read_head, switch,
};

use super::ChangeTurn;
use super::moving::{ChangeOutcome, Relocation, relocate};
use super::parking::{LocalChanges, Reason};
use super::remotes::find_followed;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Da dove parte un branch nuovo, e se lavorarci subito.
#[derive(Debug)]
pub struct StartOfBranch {
    pub commit: CommitId,
    /// Manca se si resta sul branch di prima.
    pub switch: Option<LocalChanges>,
}

pub async fn create_branch(
    turn: &ChangeTurn,
    name: &ReferenceName,
    start: StartOfBranch,
) -> Result<ChangeOutcome, OperationError> {
    let label = UndoLabel::BranchCreated {
        name: name.to_string(),
    };
    let created = async || {
        let branch = NamedReference::branch(name);
        NamedReference::read(turn.git().reader(), turn.layout(), branch).await
    };
    let StartOfBranch { commit, switch } = start;
    if let Some(local_changes) = switch {
        let destination = Destination::NewBranch {
            name,
            start: commit,
        };
        return go(turn, destination, label, local_changes).await;
    }
    talea_git::create_branch(turn.git(), turn.layout(), name, commit).await?;
    let back = Inverse::DeleteBranch {
        name: name.clone(),
        created: created().await?,
    };
    turn.journal().record(UndoStep::new(label, vec![back]));
    // Non ha sostituito nessun file: ciò che è nel cestino riguarda un'altra operazione.
    Ok(ChangeOutcome::Done {
        is_work_stashed: false,
        stray_commits: 0,
        kept_in_trash: Vec::new(),
    })
}

pub async fn switch_branch(
    turn: &ChangeTurn,
    name: &ReferenceName,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let label = UndoLabel::Switched {
        to: name.to_string(),
    };
    go(turn, Destination::Branch(name), label, local_changes).await
}

/// Come [`switch_branch`], dopo aver portato il branch da `known` a un commit che ne è la continuazione. Succedono
/// tutte e due le cose, o nessuna.
pub async fn switch_branch_at(
    turn: &ChangeTurn,
    name: &ReferenceName,
    (known, commit): (&NamedReference, CommitId),
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let label = UndoLabel::Switched {
        to: name.to_string(),
    };
    let advanced = NamedReference::at(known.name.clone(), commit);
    advanced.restore(git, layout, known).await?;
    let back = Inverse::SetReference {
        before: known.clone(),
        after: advanced.clone(),
    };
    let destination = Destination::Branch(name);
    let outcome = go_with(turn, destination, label, local_changes, Some(back)).await;
    // Se ci si è arrivati comunque il branch resta lì: riportandolo indietro tutti i suoi file sembrerebbero
    // modificati.
    let is_elsewhere = async || {
        let head = read_head(git.reader(), layout).await;
        head.is_ok_and(|head| head.branch() != Some(name.as_str()))
    };
    if !matches!(outcome, Ok(ChangeOutcome::Done { .. }))
        && is_elsewhere().await
        && let Err(error) = known.restore(git, layout, &advanced).await
    {
        tracing::warn!(%error, "a branch stays ahead of where it was");
    }
    outcome
}

/// Crea il branch locale che segue quello di un remoto, e ci passa.
pub async fn track_branch(
    turn: &ChangeTurn,
    remote: &ReferenceName,
    name: &ReferenceName,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let label = UndoLabel::BranchCreated {
        name: name.to_string(),
    };
    let followed = AnyBranch::Remote {
        remote: remote.clone(),
        name: name.clone(),
    };
    let upstream = find_followed(turn, &followed).await?;
    let destination = Destination::Tracking {
        name,
        upstream: &upstream,
    };
    go(turn, destination, label, local_changes).await
}

/// Passa a un commit, senza branch.
pub async fn detach_head(
    turn: &ChangeTurn,
    commit: CommitId,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let label = UndoLabel::switched_to(&Head::Detached { commit });
    go(turn, Destination::Commit(commit), label, local_changes).await
}

async fn go(
    turn: &ChangeTurn,
    destination: Destination<'_>,
    label: UndoLabel,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    go_with(turn, destination, label, local_changes, None).await
}

/// `also` è ciò che va annullato insieme allo spostamento.
async fn go_with(
    turn: &ChangeTurn,
    destination: Destination<'_>,
    label: UndoLabel,
    local_changes: LocalChanges,
    also: Option<Inverse>,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let created = match destination {
        Destination::NewBranch { name, .. } | Destination::Tracking { name, .. } => Some(name),
        _ => None,
    };
    let exists = async |name: &ReferenceName| {
        let branch = NamedReference::branch(name);
        let found = NamedReference::read(git.reader(), layout, branch).await;
        found.map(|found| found.exists())
    };
    if let Some(name) = created
        && exists(name).await?
    {
        let name = name.to_string();
        return Err(GitError::NameTaken { name }.into());
    }
    let relocation = Relocation {
        label,
        arrivals: vec![Arrival::Whole {
            commit: destination.start(),
        }],
        aside: local_changes.into(),
        into: None,
        reason: Reason::moving(),
        merge: None,
        mover: HeadMover::Switch,
    };
    let work = async |()| switch(git, layout, destination).await;
    let born = match created {
        Some(name) => {
            let start = destination.start();
            let commit = if let Some(commit) = CommitId::parse(&start) {
                Some(commit)
            } else {
                let start = NamedReference::read(git.reader(), layout, start).await?;
                start.commit()
            };
            commit.map(|commit| NamedReference::at(NamedReference::branch(name), commit))
        }
        None => None,
    };
    let mut without_branch = None;
    let mut outcome = relocate(
        turn,
        relocation,
        ready(Ok(())),
        work,
        async |after, before| {
            if let Head::Detached { commit } = &before {
                without_branch = Some(*commit);
            }
            // Va eliminato dopo averlo lasciato, e solo se è ancora dove è nato: ciò che ci si aggiunge è di qualcun
            // altro.
            let created = created.zip(born.clone()).map(|(name, created)| {
                let name = name.clone();
                Inverse::DeleteBranch { name, created }
            });
            let back = Inverse::GoBack {
                from: after,
                to: before,
            };
            Ok([back].into_iter().chain(created).chain(also).collect())
        },
    )
    .await;
    if let Err(error) = &outcome
        && error.code != ErrorCode::NameTaken
        && let (Some(name), Some(born)) = (created, born)
        && NamedReference::read(git.reader(), layout, born.name.clone()).await? == born
    {
        // Git lo crea anche se poi non riesce a sostituire un file: prima non c'era. Se però intanto ha altri commit,
        // li ha messi lì qualcun altro.
        talea_git::delete_branch(git, layout, name).await?;
    }
    if let Ok(ChangeOutcome::Done { stray_commits, .. }) = &mut outcome
        && let Some(commit) = without_branch
    {
        // Il passaggio è riuscito comunque: se non si riesce a contarli lo si scopre dalla storia.
        let count = count_unreachable(git.reader(), layout, commit).await;
        *stray_commits = count.unwrap_or_default();
    }
    outcome
}

pub async fn rename_branch(
    turn: &ChangeTurn,
    name: &ReferenceName,
    new_name: &ReferenceName,
) -> Result<(), OperationError> {
    talea_git::rename_branch(turn.git(), turn.layout(), name, new_name).await?;
    let label = UndoLabel::BranchRenamed {
        from: name.to_string(),
        to: new_name.to_string(),
    };
    let back = Inverse::RenameBranch {
        from: new_name.clone(),
        to: name.clone(),
    };
    turn.journal().record(UndoStep::new(label, vec![back]));
    Ok(())
}

/// Com'è andata l'eliminazione di un branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BranchDeletion {
    Deleted,
    /// Non è stato eliminato, perché dei commit si trovano soltanto lì.
    Unmerged {
        commits: u64,
    },
}

/// Elimina un branch, se nessun commit si trova soltanto lì.
pub async fn delete_merged_branch(
    turn: &ChangeTurn,
    name: &ReferenceName,
) -> Result<BranchDeletion, OperationError> {
    let commits = count_only_in_branch(turn.git().reader(), turn.layout(), name).await?;
    if commits > 0 {
        return Ok(BranchDeletion::Unmerged { commits });
    }
    delete_branch(turn, name).await?;
    Ok(BranchDeletion::Deleted)
}

/// Elimina un branch, con i commit che si trovano soltanto lì.
pub async fn delete_branch(turn: &ChangeTurn, name: &ReferenceName) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let branch = NamedReference::branch(name);
    let known = NamedReference::read(git.reader(), layout, branch).await?;
    let commit = known.commit().ok_or_else(|| {
        let detail = format!("the branch {name} does not exist any more");
        OperationError::new(ErrorCode::FilesChanged, detail)
    })?;
    let settings = read_branch_settings(git.reader(), layout, name).await?;
    talea_git::delete_branch(git, layout, name).await?;
    let label = UndoLabel::BranchDeleted {
        name: name.to_string(),
    };
    let back = Inverse::RestoreBranch {
        name: name.clone(),
        commit,
        settings,
    };
    turn.journal().record(UndoStep::new(label, vec![back]));
    Ok(())
}
