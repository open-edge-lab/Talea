//! Ciò che le operazioni hanno in comune.

use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, Program, RepositoryId, RepositoryLayout, Risk};
use talea_git::{ChangingGit, Git, GitInstallation, SearchEnvironment, read_programs};
use tokio::sync::OnceCell;

use crate::changes::TrashCan;
use crate::editor::{EditorEnvironment, Launch};
use crate::folder_access::FolderAccess;
use crate::history::{HistoryReader, HistorySource};
use crate::open_repositories::{OpenRepositories, OpenRepository};
use crate::settings::{Settings, chosen_by_repository};

/// Ciò che un'interfaccia sceglie quando avvia il motore.
#[derive(Debug)]
pub struct AppParts {
    pub search: SearchEnvironment,
    pub folder_access: FolderAccess,
    pub settings: Settings,
    pub trash: TrashCan,
    pub editors: EditorEnvironment,
}

impl AppParts {
    /// Con il git e il cestino di questo PC.
    pub fn of_this_computer(folder_access: FolderAccess, settings: Settings) -> Self {
        Self {
            search: SearchEnvironment::from_process(),
            folder_access,
            settings,
            trash: TrashCan::System,
            editors: EditorEnvironment::of_this_computer(),
        }
    }
}

#[derive(Debug)]
pub struct AppState {
    search: SearchEnvironment,
    git: OnceCell<Git>,
    repositories: OpenRepositories,
    folder_access: FolderAccess,
    settings: Settings,
    trash: TrashCan,
    editors: EditorEnvironment,
}

impl AppState {
    pub(crate) fn new(parts: AppParts) -> Self {
        let AppParts {
            search,
            folder_access,
            settings,
            trash,
            editors,
        } = parts;
        Self {
            search,
            git: OnceCell::new(),
            repositories: OpenRepositories::default(),
            folder_access,
            settings,
            trash,
            editors,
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
        let seen = self.settings.trusted_programs(repository.layout()).await?;
        let is_trusted = match seen {
            // Quasi sempre: così non serve chiedere a git quali siano i programmi.
            None => false,
            // Se da allora sono cambiati, l'utente deve poterli rivedere.
            Some(seen) => seen == chosen_by_repository(&self.programs(repository).await?),
        };
        Ok(if is_trusted {
            git.running_filters()
        } else {
            git.clone()
        })
    }

    /// Git per modificare un repository. Se quest'ultimo ha programmi suoi, solo quando l'utente se ne
    /// fida: un hook o un filtro parte anche mentre si prepara un commit.
    pub(crate) async fn changing_git(
        &self,
        repository: &OpenRepository,
    ) -> Result<ChangingGit, OperationError> {
        let chosen = chosen_by_repository(&self.programs(repository).await?);
        if !chosen.is_empty() {
            let trusted = self.settings.trusted_programs(repository.layout()).await?;
            if trusted != Some(chosen) {
                return Err(OperationError::new(
                    ErrorCode::ProgramsNotTrusted,
                    "the repository runs programs that the user has not approved",
                ));
            }
        }
        Ok(self.git().await?.for_changes())
    }

    /// Programmi che git può avviare lavorando sul repository.
    pub(crate) async fn programs(
        &self,
        repository: &OpenRepository,
    ) -> Result<Vec<Program>, OperationError> {
        let read = read_programs(self.git().await?, repository.layout());
        Ok(repository.queue().run(Risk::Read, read).await?)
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
        HistoryReader::start(Arc::clone(repository.history()), source).await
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

    pub(crate) fn editors(&self) -> &EditorEnvironment {
        &self.editors
    }

    /// Editor con cui aprire i file di un repository.
    pub(crate) async fn editor_for(
        &self,
        git: &Git,
        layout: &RepositoryLayout,
    ) -> Result<Launch, OperationError> {
        self.editors.choose(git, layout, &self.settings).await
    }

    pub(crate) fn trash(&self) -> &TrashCan {
        &self.trash
    }
}
