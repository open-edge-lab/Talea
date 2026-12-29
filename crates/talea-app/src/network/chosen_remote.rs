//! Remoto a cui collegarsi.

use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, Remote, RepositoryId};
use talea_git::{GitError, Remotes, read_remotes, would_expose_account};

use crate::open_repositories::OpenRepository;
use crate::settings::Usage;
use crate::state::AppState;

/// Uno di quelli del repository.
#[derive(Debug)]
pub struct ChosenRemote {
    repository: Arc<OpenRepository>,
    remote: Remote,
    /// Vero se il repository non ne ha altri.
    is_only: bool,
}

/// Chi ha detto a quale remoto collegarsi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedBy {
    /// L'utente ne ha indicato un branch o un tag, per eliminarlo.
    User,
    /// La configurazione. Anche quando si sceglie dove pubblicare: è lei a proporlo, e si vede solo un nome.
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
        Self::among(&known, state, repository, name).await
    }

    /// Come [`Self::find`], se i remoti si sono già letti.
    pub async fn among(
        known: &Remotes,
        state: &AppState,
        repository: Arc<OpenRepository>,
        name: Option<&str>,
    ) -> Result<Self, OperationError> {
        let found = match name {
            Some(name) => known.named(name),
            None => known.current(),
        };
        let remote = found.cloned().ok_or_else(|| GitError::RemoteUnknown {
            name: name.unwrap_or_default().to_owned(),
        })?;
        let access = state.folder_access();
        let others = remote.sends_to.iter().filter(|it| **it != remote.url);
        for address in [&remote.url].into_iter().chain(others) {
            access
                .check_address(address, repository.layout().root())
                .await?;
        }
        Ok(Self {
            repository,
            remote,
            is_only: known.all.len() == 1,
        })
    }

    /// Il remoto, se l'utente deve prima vedere dove andrà ciò che invia: a più indirizzi, a uno diverso da quello da
    /// cui riceve, o a un remoto che fra tanti ha scelto la configurazione. Un repository ricevuto da altri potrebbe
    /// mandare il suo lavoro anche a loro, e il nome del remoto non lo direbbe. Dopo la prima volta lo sa.
    pub async fn unconfirmed(
        &self,
        state: &AppState,
        named_by: NamedBy,
    ) -> Result<Option<Remote>, OperationError> {
        let is_expected = named_by == NamedBy::User || self.is_only;
        if is_expected && !self.remote.sends_elsewhere {
            return Ok(None);
        }
        let (settings, layout) = (state.settings(), self.repository.layout());
        for address in &self.remote.sends_to {
            if !settings.has_used(layout, address, Usage::Sending).await? {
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
            settings
                .remember_use(layout, address, Usage::Sending)
                .await?;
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
        let (settings, layout) = (state.settings(), self.repository.layout());
        let is_used = settings.has_used(layout, &self.remote.url, Usage::Receiving);
        is_used.await
    }

    /// L'utente ci ha inviato qualcosa. Se si riceve da un altro indirizzo, quello non l'ha usato.
    pub async fn remember_sending(&self, state: &AppState) {
        if !self.remote.sends_elsewhere {
            self.remember_use(state, Usage::Sending).await;
            self.remember(state).await;
        }
    }

    /// L'utente ha ricevuto da lì.
    pub async fn remember(&self, state: &AppState) {
        self.remember_use(state, Usage::Receiving).await;
    }

    async fn remember_use(&self, state: &AppState, usage: Usage) {
        let (settings, layout) = (state.settings(), self.repository.layout());
        let remembered = settings.remember_use(layout, &self.remote.url, usage);
        if let Err(error) = remembered.await {
            // Al più Talea chiederà una volta di troppo, o non controllerà da sé.
            tracing::warn!(%error, "the use of a remote was not remembered");
        }
    }
}
