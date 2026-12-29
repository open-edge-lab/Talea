//! I commit di una richiesta: si scaricano solo quando servono, e solo quelli.

use talea_core::{CommitId, OperationError, ProjectPlace, RepositoryId, Risk};
use talea_git::{read_absent, read_common_commits_of};
use talea_hosting::HostingSite;

use super::{HostedProject, HostedProjects};
use crate::network::ChosenRemote;
use crate::state::AppState;

/// Fa in modo che una richiesta si possa leggere qui, e dice da che commit comincia ciò che porta. `base` e `head` sono
/// quelli che ha detto il servizio.
pub async fn fetch_request(
    state: &AppState,
    id: &RepositoryId,
    place: &ProjectPlace,
    (base, head): (CommitId, CommitId),
    operation: &'static str,
) -> Result<CommitId, OperationError> {
    let site = state.accounts().site(&place.server).await?;
    let projects = HostedProjects::read(state, id).await?;
    let hosted = projects.at(site.service, place);
    bring_commits(state, id, &hosted, &[head, base], operation).await?;
    let repository = state.repository(id).await?;
    let git = state.git().await?;
    let common = read_common_commits_of(git, repository.layout(), base, head);
    let common = repository.queue().run(Risk::Read, common).await?;
    // Due storie che non si toccano si confrontano per intero.
    Ok(common.first().copied().unwrap_or(base))
}

/// Scarica i commit che mancano, se ne mancano.
pub async fn bring_commits(
    state: &AppState,
    id: &RepositoryId,
    hosted: &HostedProject,
    commits: &[CommitId],
    operation: &'static str,
) -> Result<(), OperationError> {
    let repository = state.repository(id).await?;
    let git = state.git().await?;
    let looking = read_absent(git, repository.layout(), commits);
    let absent = repository.queue().run(Risk::Read, looking).await?;
    if absent.is_empty() {
        return Ok(());
    }
    // Da un progetto senza remoto si scarica dal suo indirizzo, con l'account collegato.
    let place = match &hosted.remote {
        Some(name) => {
            let remote = ChosenRemote::find(state, id, Some(name)).await?;
            remote.name().to_owned()
        }
        None => HostingSite {
            service: hosted.service,
            server: hosted.place.server.clone(),
        }
        .clone_address(&hosted.place.project),
    };
    let network = state.connect_for_user(id, operation, &place).await?;
    network.fetch_commits(&place, &absent).await
}
