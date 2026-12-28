//! Remoto a cui collegarsi.

use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, Remote, RepositoryId};
use talea_git::{GitError, read_remotes, would_expose_account};

use crate::open_repositories::OpenRepository;
use crate::state::AppState;

/// Uno di quelli del repository.
#[derive(Debug)]
pub struct ChosenRemote {
    repository: Arc<OpenRepository>,
    remote: Remote,
    /// Vero se è quello da cui riceve il branch corrente.
    is_current: bool,
}

/// Chi ha detto a quale remoto inviare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedBy {
    User,
    Settings,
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
        let access = state.folder_access();
        for address in [&remote.url].into_iter().chain(&remote.sends_to) {
            access
                .check_address(address, repository.layout().root())
                .await?;
        }
        let is_current = known.current().is_some_and(|it| it.name == remote.name);
        Ok(Self {
            repository,
            remote,
            is_current,
        })
    }

    /// Il remoto, se l'utente deve prima vedere dove andrà ciò che invia: a più indirizzi, a uno diverso da quello da
    /// cui riceve, o a un remoto che ha scelto solo la configurazione. Un repository ricevuto da altri potrebbe mandare
    /// il suo lavoro anche a loro, e il nome del remoto non lo direbbe. Dopo la prima volta lo sa.
    pub async fn unconfirmed(
        &self,
        state: &AppState,
        named_by: NamedBy,
    ) -> Result<Option<Remote>, OperationError> {
        let is_named = named_by == NamedBy::User || self.is_current;
        if is_named && self.remote.sends_where_it_receives() {
            return Ok(None);
        }
        let (settings, layout) = (state.settings(), self.repository.layout());
        for address in &self.remote.sends_to {
            if !settings.is_connected(layout, address).await? {
                return Ok(Some(self.remote.clone()));
            }
        }
        Ok(None)
    }

    /// L'utente ha visto tutti gli indirizzi a cui si invia. Non riesce se nel frattempo sono cambiati.
    pub async fn confirm(&self, state: &AppState, seen: &[String]) -> Result<(), OperationError> {
        if self.remote.sends_to != seen {
            let detail = "the remote no longer sends to the addresses that were confirmed";
            return Err(OperationError::new(ErrorCode::FilesChanged, detail));
        }
        let (settings, layout) = (state.settings(), self.repository.layout());
        for address in seen {
            settings.remember_connection(layout, address).await?;
        }
        Ok(())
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
    /// contattare un server scelto da loro: prima l'utente lo usa una volta. E da sola Talea non manda una password in
    /// chiaro: su un'altra rete, al posto di quel server può rispondere chiunque.
    pub async fn can_be_checked(&self, state: &AppState) -> Result<bool, OperationError> {
        if self.remote.updates_branches || would_expose_account(&self.remote.url) {
            return Ok(false);
        }
        let settings = state.settings();
        let is_used = settings.is_connected(self.repository.layout(), &self.remote.url);
        is_used.await
    }

    /// L'utente ci ha inviato qualcosa. Se si riceve da un altro indirizzo, quello non l'ha usato.
    pub async fn remember_sending(&self, state: &AppState) {
        if self.remote.sends_where_it_receives() {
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
