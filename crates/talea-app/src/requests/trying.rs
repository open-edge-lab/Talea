//! Provare una richiesta: passare a un branch con i suoi commit, anche se arriva dalla copia di qualcun altro.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{
    AnyBranch, ChangeRequestSummary, CommitId, ErrorCode, HostingService, OperationError,
    ProjectPlace, ReferenceName, RepositoryId,
};
use talea_git::{
    NamedReference, count_added_since, follow_branch, read_common_commits_of, read_head,
};
use talea_hosting::ReadChangeRequest;

use super::fetching::bring_commits;
use super::projects::{TrialBranch, numbered_branch, numbered_names};
use super::{HostedProject, HostedProjects};
use crate::changes::{
    ChangeOutcome, ChangeTurn, Incoming, LocalChanges, StartOfBranch, advance_to, create_branch,
    is_open_elsewhere, switch_branch, switch_branch_at,
};
use crate::network::ChosenRemote;
use crate::state::AppState;
use crate::undo::UndoLabel;

/// Una richiesta, com'è mentre l'utente la guarda.
#[derive(Debug, Clone, Copy)]
pub struct SeenRequest<'a> {
    pub place: &'a ProjectPlace,
    pub number: u32,
    /// Il suo ultimo commit.
    pub head: CommitId,
}

/// Com'è andata, e in che branch ci si trova.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Tried {
    pub branch: ReferenceName,
    pub outcome: ChangeOutcome,
    /// Commit del branch che la richiesta non contiene: li ha aggiunti l'utente, o chi l'ha aperta li ha tolti.
    pub other_commits: u64,
}

/// Passa a un branch con i commit che l'utente ha visto. Se intanto la richiesta è cambiata non si prova nulla: prima
/// va guardata.
pub async fn try_request(
    state: &AppState,
    id: &RepositoryId,
    seen: SeenRequest<'_>,
    local_changes: LocalChanges,
    operation: &'static str,
) -> Result<Tried, OperationError> {
    let SeenRequest {
        place,
        number,
        head,
    } = seen;
    let accounts = state.accounts();
    let site = accounts.site(&place.server).await?;
    let project = place.project.clone();
    let reading = ReadChangeRequest { project, number };
    let request = accounts.call(&place.server, &reading).await?.summary;
    if request.head != head {
        return Err(changed());
    }
    let projects = HostedProjects::read(state, id).await?;
    let hosted = projects.at(site.service, place);
    let trial = projects.trial_branch(&hosted, &request).await?;
    let trial = bring_branch(state, id, (&hosted, &request), trial, operation).await?;
    // La rete e le modifiche hanno due turni, sempre in quest'ordine.
    let turn = state.change(id).await?;
    go_to(&turn, trial, (site.service, number), head, local_changes).await
}

fn changed() -> OperationError {
    let detail = "the request has other commits now";
    OperationError::new(ErrorCode::ChangeRequestChanged, detail)
}

/// Scarica i commit di una richiesta. Il branch da seguire manca se nel frattempo è stato eliminato.
async fn bring_branch(
    state: &AppState,
    id: &RepositoryId,
    (hosted, request): (&HostedProject, &ChangeRequestSummary),
    trial: TrialBranch,
    operation: &'static str,
) -> Result<TrialBranch, OperationError> {
    if let Some(remote) = &trial.remote {
        let remote = ChosenRemote::find(state, id, Some(remote.as_str())).await?;
        let connecting = state.connect_for_user(id, operation, remote.name());
        let network = connecting.await?;
        let fetching = network.fetch_branch(remote.name(), &request.branch);
        match fetching.await? {
            Some(commit) if commit == request.head => return Ok(trial),
            // Ne è arrivato un altro proprio adesso.
            Some(_) => return Err(changed()),
            None => {}
        }
    }
    // Non c'è un branch da seguire: i commit il servizio li ha comunque.
    bring_commits(state, id, hosted, &[request.head], operation).await?;
    Ok(numbered_branch(hosted.service, request))
}

/// Dove si può provare un commit senza toccare quelli dell'utente.
enum Place {
    /// Un branch che non c'è ancora.
    New {
        name: ReferenceName,
        remote: Option<ReferenceName>,
    },
    /// Uno che lo contiene già. Dopo possono esserci commit dell'utente.
    Ready { name: ReferenceName },
    /// Uno che ci può arrivare.
    Behind {
        name: ReferenceName,
        known: NamedReference,
    },
}

async fn go_to(
    turn: &ChangeTurn,
    trial: TrialBranch,
    request: (HostingService, u32),
    commit: CommitId,
    local_changes: LocalChanges,
) -> Result<Tried, OperationError> {
    let head = read_head(turn.git().reader(), turn.layout()).await?;
    let is_here = |name: &ReferenceName| head.branch() == Some(name.as_str());
    let (branch, outcome) = match find_place(turn, trial, request, commit).await? {
        Place::New { name, remote } => {
            // Da quel commit, e non dal branch del remoto: intanto può essere andato avanti.
            let switch = Some(local_changes);
            let start = StartOfBranch { commit, switch };
            let outcome = create_branch(turn, &name, start).await?;
            if let Some(remote) = remote
                && matches!(outcome, ChangeOutcome::Done { .. })
            {
                follow(turn, &name, remote).await;
            }
            (name, outcome)
        }
        Place::Ready { name } if is_here(&name) => (name, ChangeOutcome::Unchanged),
        Place::Ready { name } => {
            let outcome = switch_branch(turn, &name, local_changes).await?;
            (name, outcome)
        }
        Place::Behind { name, .. } if is_here(&name) => {
            let branch = AnyBranch::Local { name: name.clone() };
            let incoming = Incoming {
                commit,
                label: UndoLabel::FastForwarded {
                    to: branch.to_string(),
                },
                branch,
                aside: local_changes.into(),
                lets_choose: false,
                into: Some(name.to_string()),
            };
            let outcome = advance_to(turn, &incoming).await?;
            (name, outcome)
        }
        Place::Behind { name, known } => {
            let outcome = switch_branch_at(turn, &name, (&known, commit), local_changes).await?;
            (name, outcome)
        }
    };
    let (git, layout) = (turn.git().reader(), turn.layout());
    let others = count_added_since(git, layout, commit, &branch).await;
    let other_commits = others.unwrap_or_else(|error| {
        // Il branch è comunque quello giusto.
        tracing::warn!(%error, "the other commits of a tried request were not counted");
        0
    });
    Ok(Tried {
        branch,
        outcome,
        other_commits,
    })
}

/// Un branch appena creato segue quello del remoto con lo stesso nome. Se non ci riesce lo si può fare dopo.
async fn follow(turn: &ChangeTurn, name: &ReferenceName, remote: ReferenceName) {
    let followed = AnyBranch::Remote {
        remote,
        name: name.clone(),
    };
    let following = follow_branch(turn.git(), turn.layout(), name, Some(&followed));
    if let Err(error) = following.await {
        tracing::warn!(%error, "a new branch does not follow the one of its remote");
    }
}

/// Il branch scelto, se si può usare. Se no il primo con il numero della richiesta: chi l'ha aperta può aver riscritto
/// i suoi commit, l'utente può averne aggiunti altri, e un altro progetto può avere una richiesta con lo stesso numero.
async fn find_place(
    turn: &ChangeTurn,
    trial: TrialBranch,
    (service, number): (HostingService, u32),
    commit: CommitId,
) -> Result<Place, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let TrialBranch { name, remote } = trial;
    let others = numbered_names(service, number).filter(|other| *other != name);
    let first = [(name.clone(), remote)].into_iter();
    for (name, remote) in first.chain(others.map(|name| (name, None))) {
        let known = NamedReference::read(git, layout, NamedReference::branch(&name)).await?;
        let Some(tip) = known.commit() else {
            return Ok(Place::New { name, remote });
        };
        let bases = read_common_commits_of(git, layout, tip, commit).await?;
        if bases.contains(&commit) {
            return Ok(Place::Ready { name });
        }
        // Se ci si lavora in un'altra cartella, spostandolo i suoi file sembrerebbero tutti modificati.
        if bases.contains(&tip) && !is_open_elsewhere(turn, &known).await? {
            return Ok(Place::Behind { name, known });
        }
    }
    let detail = format!("there is no free name to try the request {number}");
    Err(OperationError::new(ErrorCode::NameTaken, detail))
}
