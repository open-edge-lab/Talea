//! Remoto a cui collegarsi.

use std::sync::Arc;

use talea_core::{OperationError, Remote, RepositoryId};
use talea_git::{GitError, read_remotes};

use crate::open_repositories::OpenRepository;
use crate::state::AppState;

/// Uno di quelli del repository.
#[derive(Debug)]
pub struct ChosenRemote {
    repository: Arc<OpenRepository>,
    remote: Remote,
}

impl ChosenRemote {
    /// Quello indicato, o quello con cui lavora il branch corrente.
    pub async fn find(
        state: &AppState,
        id: &RepositoryId,
        name: Option<&str>,
    ) -> Result<Self, OperationError> {
        let repository = state.repository(id).await?;
        // Senza mettersi in coda: chi scarica non aspetta un commit fermo su un hook.
        let known = read_remotes(state.git().await?, repository.layout()).await?;
        let found = match name {
            Some(name) => known.named(name),
            None => known.current(),
        };
        let remote = found.cloned().ok_or_else(|| GitError::RemoteUnknown {
            name: name.unwrap_or_default().to_owned(),
        })?;
        Ok(Self { repository, remote })
    }

    /// Quello indicato, o quello a cui invia il branch corrente.
    pub async fn find_for_sending(
        state: &AppState,
        id: &RepositoryId,
        name: Option<&str>,
    ) -> Result<Self, OperationError> {
        if name.is_some() {
            return Self::find(state, id, name).await;
        }
        let repository = state.repository(id).await?;
        let known = read_remotes(state.git().await?, repository.layout()).await?;
        let usual = known.for_sending().map(|remote| remote.name.clone());
        Self::find(state, id, usual.as_deref()).await
    }

    pub fn name(&self) -> &str {
        &self.remote.name
    }

    /// Senza password.
    pub fn url(&self) -> &str {
        &self.remote.url
    }

    /// Vero se Talea può chiedergli da sé se c'è qualcosa di nuovo. Aprendo un repository ricevuto da altri non si deve
    /// contattare un server scelto da loro: prima l'utente lo usa una volta.
    pub async fn can_be_checked(&self, state: &AppState) -> Result<bool, OperationError> {
        let settings = state.settings();
        let is_used = settings.is_connected(self.repository.layout(), &self.remote.url);
        Ok(!self.remote.updates_branches && is_used.await?)
    }

    /// L'utente ci ha inviato qualcosa. Se si riceve da un altro indirizzo, quello non l'ha usato.
    pub async fn remember_sending(&self, state: &AppState) {
        if self.remote.push_url.is_none() {
            self.remember(state).await;
        }
    }

    /// L'utente lo sta usando.
    pub async fn remember(&self, state: &AppState) {
        let settings = state.settings();
        let remembered = settings.remember_connection(self.repository.layout(), &self.remote.url);
        if let Err(error) = remembered.await {
            // Si perdono solo i controlli automatici.
            tracing::warn!(%error, "the use of a remote was not remembered");
        }
    }
}
