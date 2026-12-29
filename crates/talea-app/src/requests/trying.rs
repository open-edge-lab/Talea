//! Provare una richiesta: passare al suo branch, anche se arriva dalla copia di qualcun altro.

use talea_core::{
    AnyBranch, ChangeRequestSummary, CommitId, OperationError, ProjectPlace, RepositoryId,
};
use talea_git::{NamedReference, read_head, read_merge_bases};
use talea_hosting::ReadChangeRequest;

use super::fetching::bring_commits;
use super::projects::{TrialBranch, numbered_branch};
use super::{HostedProject, HostedProjects};
use crate::changes::{
    ChangeOutcome, ChangeTurn, Incoming, LocalChanges, StartOfBranch, advance_to, create_branch,
    switch_branch, track_branch,
};
use crate::network::ChosenRemote;
use crate::state::AppState;
use crate::undo::UndoLabel;

/// Passa al branch di una richiesta, com'è adesso. Se quello locale c'è già lo porta avanti, purché l'utente non ci
/// abbia aggiunto dei commit.
pub async fn try_request(
    state: &AppState,
    id: &RepositoryId,
    (place, number): (&ProjectPlace, u32),
    local_changes: LocalChanges,
    operation: &'static str,
) -> Result<ChangeOutcome, OperationError> {
    let accounts = state.accounts();
    let site = accounts.site(&place.server).await?;
    let project = place.project.clone();
    let reading = ReadChangeRequest { project, number };
    let request = accounts.call(&place.server, &reading).await?.summary;
    let projects = HostedProjects::read(state, id).await?;
    let hosted = projects.at(site.service, place);
    let trial = projects.trial_branch(&hosted, &request).await?;
    let (trial, commit) = bring_branch(state, id, (&hosted, &request), trial, operation).await?;
    // La rete e le modifiche hanno due turni, sempre in quest'ordine.
    let turn = state.change(id).await?;
    go_to(&turn, &trial, commit, local_changes).await
}

/// Scarica il branch di una richiesta, e dice a che commit si trova.
async fn bring_branch(
    state: &AppState,
    id: &RepositoryId,
    (hosted, request): (&HostedProject, &ChangeRequestSummary),
    trial: TrialBranch,
    operation: &'static str,
) -> Result<(TrialBranch, CommitId), OperationError> {
    if let Some(remote) = &trial.remote {
        let remote = ChosenRemote::find(state, id, Some(remote.as_str())).await?;
        let connecting = state.connect_for_user(id, operation, remote.name());
        let network = connecting.await?;
        let fetching = network.fetch_branch(remote.name(), &request.branch);
        if let Some(commit) = fetching.await? {
            return Ok((trial, commit));
        }
    }
    // Non c'è un branch da seguire, o nel frattempo è stato eliminato: i commit il servizio li ha ancora.
    bring_commits(state, id, hosted, &[request.head], operation).await?;
    Ok((numbered_branch(hosted.service, request), request.head))
}

async fn go_to(
    turn: &ChangeTurn,
    trial: &TrialBranch,
    commit: CommitId,
    local_changes: LocalChanges,
) -> Result<ChangeOutcome, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let TrialBranch { name, remote } = trial;
    let known = NamedReference::read(git, layout, NamedReference::branch(name)).await?;
    if !known.exists() {
        if let Some(remote) = remote {
            return track_branch(turn, remote, name, local_changes).await;
        }
        let switch = Some(local_changes);
        return create_branch(turn, name, StartOfBranch { commit, switch }).await;
    }
    let head = read_head(git, layout).await?;
    let mut outcome = ChangeOutcome::Unchanged;
    if head.branch() != Some(name.as_str()) {
        outcome = switch_branch(turn, name, local_changes).await?;
        if !matches!(outcome, ChangeOutcome::Done { .. }) {
            return Ok(outcome);
        }
    }
    let head = NamedReference::read(git, layout, "HEAD".to_owned()).await?;
    let bases = read_merge_bases(git, layout, commit).await?;
    let is_behind = head.commit() != Some(commit) && bases.first().copied() == head.commit();
    if !is_behind {
        return Ok(outcome);
    }
    let branch = AnyBranch::Local { name: name.clone() };
    let incoming = Incoming {
        commit,
        label: UndoLabel::FastForwarded {
            to: branch.to_string(),
        },
        branch,
        aside: local_changes.into(),
        lets_choose: false,
    };
    Ok(outcome.followed_by(advance_to(turn, &incoming).await?))
}
