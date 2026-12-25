//! Ciò che le operazioni hanno in comune.

use talea_core::OperationError;
use talea_git::{Git, GitInstallation, SearchEnvironment};
use tokio::sync::OnceCell;

use crate::folder_access::FolderAccess;
use crate::open_repositories::OpenRepositories;

#[derive(Debug)]
pub struct AppState {
    search: SearchEnvironment,
    git: OnceCell<Git>,
    repositories: OpenRepositories,
    folder_access: FolderAccess,
}

impl AppState {
    pub(crate) fn new(search: SearchEnvironment, folder_access: FolderAccess) -> Self {
        Self {
            search,
            git: OnceCell::new(),
            repositories: OpenRepositories::default(),
            folder_access,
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

    pub(crate) fn repositories(&self) -> &OpenRepositories {
        &self.repositories
    }

    pub(crate) fn folder_access(&self) -> &FolderAccess {
        &self.folder_access
    }
}
