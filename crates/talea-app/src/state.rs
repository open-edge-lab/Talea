//! Ciò che le operazioni hanno in comune.

use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, RepositoryId};
use talea_git::{Git, GitInstallation, SearchEnvironment};
use tokio::sync::OnceCell;

use crate::folder_access::FolderAccess;
use crate::history::{HistoryReader, HistorySource};
use crate::open_repositories::{OpenRepositories, OpenRepository};
use crate::settings::Settings;

#[derive(Debug)]
pub struct AppState {
    search: SearchEnvironment,
    git: OnceCell<Git>,
    repositories: OpenRepositories,
    folder_access: FolderAccess,
    settings: Settings,
}

impl AppState {
    pub(crate) fn new(
        search: SearchEnvironment,
        folder_access: FolderAccess,
        settings: Settings,
    ) -> Self {
        Self {
            search,
            git: OnceCell::new(),
            repositories: OpenRepositories::default(),
            folder_access,
            settings,
        }
    }

    /// Git di questo PC, cercato al primo uso.
    ///
    /// Un fallimento non viene ricordato: chi installa git a Talea già aperto può riprovare.
    pub(crate) async fn git(&self) -> Result<&Git, OperationError> {
        let git = self
            .git
            .get_or_try_init(async || GitInstallation::find(&self.search).await.map(Git::new))
            .await?;
        Ok(git)
    }

    /// Git per confrontare i file di lavoro: avvia i filtri del repository solo se l'utente se ne
    /// fida.
    pub(crate) async fn content_git(
        &self,
        repository: &OpenRepository,
    ) -> Result<Git, OperationError> {
        let git = self.git().await?;
        let is_trusted = self.settings.is_trusted(repository.layout()).await?;
        Ok(if is_trusted {
            git.running_filters()
        } else {
            git.clone()
        })
    }

    /// Repository aperto, dopo aver verificato che le sue cartelle siano ancora quelle di allora.
    ///
    /// Fra un'operazione e l'altra una cartella può essere stata sostituita con un collegamento
    /// verso un posto non permesso.
    pub(crate) async fn repository(
        &self,
        id: &RepositoryId,
    ) -> Result<Arc<OpenRepository>, OperationError> {
        let repository = self.repositories.get(id)?;
        let current = self
            .folder_access
            .resolve_layout(repository.layout().clone())
            .await?;
        if current == *repository.layout() {
            Ok(repository)
        } else {
            let detail = format!("{id} was replaced after it was opened");
            Err(OperationError::new(ErrorCode::RepositoryNotOpen, detail))
        }
    }

    /// Storia di un repository aperto, dopo averne avviato la lettura se è la prima volta.
    pub(crate) async fn history(&self, id: &RepositoryId) -> Result<HistoryReader, OperationError> {
        let repository = self.repository(id).await?;
        let source = self.history_source(&repository).await?;
        let history = Arc::clone(repository.history());
        if !history.is_started() {
            history.refresh(source.clone()).await?;
        }
        Ok(HistoryReader { history, source })
    }

    pub(crate) async fn history_source(
        &self,
        repository: &OpenRepository,
    ) -> Result<HistorySource, OperationError> {
        Ok(HistorySource {
            git: self.git().await?.clone(),
            layout: repository.layout().clone(),
            queue: repository.queue().clone(),
        })
    }

    pub(crate) fn repositories(&self) -> &OpenRepositories {
        &self.repositories
    }

    pub(crate) fn folder_access(&self) -> &FolderAccess {
        &self.folder_access
    }

    pub(crate) fn settings(&self) -> &Settings {
        &self.settings
    }
}
