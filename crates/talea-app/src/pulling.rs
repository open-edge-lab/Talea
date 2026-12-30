//! Pull: scarica ciò che c'è di nuovo nel remoto seguito dal branch corrente, e lo unisce.

use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, RepositoryId, RepositoryLayout, Risk};
use talea_git::{Followed, Git, read_followed, read_head, read_paused, read_remotes};

use crate::changes::{FoundAt, PullOutcome, WantedPull, receive};
use crate::network::ChosenRemote;
use crate::state::AppState;

/// `operation` è il nome di quella che l'utente ha chiesto. Se non dice come, si unisce come vuole la sua
/// configurazione.
///
/// La rete e le modifiche hanno due turni: mentre si scarica l'utente può continuare a lavorare, e solo l'unione
/// aspetta che finisca. Si prendono sempre in quest'ordine.
pub async fn pull(
    state: &AppState,
    id: &RepositoryId,
    wanted: WantedPull,
    operation: &'static str,
) -> Result<PullOutcome, OperationError> {
    let repository = state.repository(id).await?;
    let (git, layout) = (state.git().await?, repository.layout());
    let reading = async {
        let remotes = async { Ok(read_remotes(git, layout).await?) };
        tokio::try_join!(find_source(git, layout), remotes)
    };
    let ((name, followed), remotes) = repository.queue().run(Risk::Read, reading).await?;
    let Some(remote) = &followed.remote else {
        // Segue un branch di questo stesso repository: non c'è nulla da scaricare.
        let turn = state.change(id).await?;
        return Box::pin(receive(&turn, &name, &followed, FoundAt::Here, wanted)).await;
    };
    let remote =
        ChosenRemote::among(&remotes, state, Arc::clone(&repository), Some(remote)).await?;
    let connecting = state.connect_for_user(id, operation, remote.name());
    let network = connecting.await?;
    remote.remember(state).await;
    let commit = network.fetch_followed(remote.name(), &followed).await?;
    network.start_joining();
    let turn = state.change(id).await?;
    let url = remote.url().to_owned();
    // In un'allocazione a sé: è grande.
    Box::pin(receive(
        &turn,
        &name,
        &followed,
        FoundAt::Remote { url, commit },
        wanted,
    ))
    .await
}

/// Il branch corrente e quello che segue. Si guarda prima di scaricare: se non si può unire nulla, è inutile.
async fn find_source(
    git: &Git,
    layout: &RepositoryLayout,
) -> Result<(String, Followed), OperationError> {
    let (head, paused) = tokio::try_join!(read_head(git, layout), read_paused(git, layout))?;
    if paused.is_some() {
        let detail = "the paused operation must be completed or abandoned first";
        return Err(OperationError::new(ErrorCode::OperationPaused, detail));
    }
    let name = head.branch().ok_or_else(|| {
        let detail = "there is no current branch";
        OperationError::new(ErrorCode::NotOnBranch, detail)
    })?;
    let followed = read_followed(git, layout, name).await?.ok_or_else(|| {
        let detail = format!("{name} does not follow a remote branch");
        OperationError::new(ErrorCode::NoUpstream, detail)
    })?;
    Ok((name.to_owned(), followed))
}
