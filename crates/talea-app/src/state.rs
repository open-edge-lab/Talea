//! Ciò che le operazioni hanno in comune.

use std::path::PathBuf;
use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, Program, RepositoryId, RepositoryLayout, Risk};
use talea_git::{
    ChangingGit, Git, GitInstallation, SearchEnvironment, read_programs, return_moved_files,
};
use tokio::sync::OnceCell;

use crate::accounts::{Accounts, HostingServices, PictureShelf, Vault};
use crate::browser::Browser;
use crate::changes::{ChangeTurn, TrashCan};
use crate::cloning::CloneSlot;
use crate::editor::{EditorEnvironment, Launch};
use crate::folder_access::FolderAccess;
use crate::history::{HistoryReader, HistorySource};
use crate::network::{AccountSources, KnownAccounts, NetworkSlot, NetworkTask, NetworkTurn};
use crate::open_repositories::{OpenRepositories, OpenRepository};
use crate::settings::{Approvals, Settings};

/// Ciò che un'interfaccia sceglie quando avvia il motore.
#[derive(Debug)]
pub struct AppParts {
    pub search: SearchEnvironment,
    pub folder_access: FolderAccess,
    pub settings: Settings,
    pub trash: TrashCan,
    pub editors: EditorEnvironment,
    pub services: HostingServices,
    pub vault: Vault,
    pub browser: Browser,
    /// Cartella in cui tenere le immagini scaricate. Se manca si scaricano ogni volta.
    pub pictures: Option<PathBuf>,
    /// Programma con cui git fa le sue domande. Se manca non gli risponde nessuno.
    pub askpass: Option<PathBuf>,
}

impl AppParts {
    /// Con il git, il cestino e il portachiavi di questo PC.
    pub fn of_this_computer(folder_access: FolderAccess, settings: Settings) -> Self {
        let services = HostingServices::public();
        let (vault, browser) = if services.are_fake() {
            (Vault::forgetful(), Browser::Memory(Arc::default()))
        } else {
            (Vault::System, Browser::System)
        };
        Self {
            search: SearchEnvironment::from_process(),
            folder_access,
            settings,
            trash: TrashCan::System,
            editors: EditorEnvironment::of_this_computer(),
            services,
            vault,
            browser,
            pictures: None,
            askpass: None,
        }
    }

    #[must_use]
    pub fn keeping_pictures_in(self, folder: PathBuf) -> Self {
        Self {
            pictures: Some(folder),
            ..self
        }
    }

    /// Git farà le sue domande avviando questo stesso eseguibile, che deve cominciare con [`crate::ask_for_git`].
    #[must_use]
    pub fn asking_for_git(self) -> Self {
        Self {
            askpass: std::env::current_exe().ok(),
            ..self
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
    browser: Browser,
    askpass: Option<PathBuf>,
    accounts: AccountSources,
    cloning: CloneSlot,
}

impl AppState {
    pub(crate) fn new(parts: AppParts) -> Self {
        let AppParts {
            search,
            folder_access,
            settings,
            trash,
            editors,
            services,
            vault,
            browser,
            pictures,
            askpass,
        } = parts;
        let connected = Accounts::new(
            services,
            vault,
            settings.clone(),
            PictureShelf::new(pictures),
        );
        Self {
            search,
            git: OnceCell::new(),
            repositories: OpenRepositories::default(),
            folder_access,
            settings,
            trash,
            editors,
            browser,
            askpass,
            accounts: AccountSources {
                known: Arc::default(),
                connected: Arc::new(connected),
            },
            cloning: CloneSlot::default(),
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
        let approvals = self.settings.approvals(repository.layout()).await?;
        let is_trusted = match approvals {
            // Quasi sempre: così non serve chiedere a git quali siano i programmi.
            None => false,
            // Se da allora sono cambiati, l'utente deve poterli rivedere.
            Some(approvals) => {
                approvals.cover(&Approvals::needed_for(&self.programs(repository).await?))
            }
        };
        Ok(if is_trusted {
            git.running_filters()
        } else {
            git.clone()
        })
    }

    /// Aspetta il proprio turno per modificare un repository aperto. Se quest'ultimo ha programmi suoi, solo
    /// quando l'utente se ne fida: un hook o un filtro parte anche mentre si prepara un commit.
    pub(crate) async fn change(&self, id: &RepositoryId) -> Result<ChangeTurn, OperationError> {
        let repository = self.repository(id).await?;
        // Prima il turno, poi il controllo: chi viene prima può portare il repository su un branch con altri
        // programmi.
        let turn = repository.queue().change_turn().await;
        return_moved_files(repository.layout());
        let (git, approvals) = self.approved_git(&repository).await?;
        Ok(ChangeTurn::new(
            repository,
            git,
            self.trash.clone(),
            approvals,
            turn,
        ))
    }

    /// Aspetta il proprio turno per parlare con un altro computer. Intanto il repository si può leggere e modificare.
    ///
    /// Niente se è un lavoro automatico, e ce n'è già un altro.
    pub(crate) async fn connect(
        &self,
        id: &RepositoryId,
        task: NetworkTask,
    ) -> Result<Option<NetworkTurn>, OperationError> {
        let repository = self.repository(id).await?;
        let (git, _) = self.approved_git(&repository).await?;
        let accounts = self.accounts.clone();
        NetworkTurn::begin(repository, git, task, accounts, self.askpass.as_deref()).await
    }

    /// Come [`Self::connect`], per ciò che ha chiesto l'utente: aspetta finché tocca a lui. `remote` è il nome di un
    /// remoto, o un indirizzo senza password.
    pub(crate) async fn connect_for_user(
        &self,
        id: &RepositoryId,
        operation: &'static str,
        remote: &str,
    ) -> Result<NetworkTurn, OperationError> {
        let task = NetworkTask {
            operation,
            remote: remote.to_owned(),
            is_automatic: false,
        };
        self.connect(id, task).await?.ok_or_else(|| {
            let detail = "another transfer is in progress";
            OperationError::new(ErrorCode::RepositoryBusy, detail)
        })
    }

    /// Chi parla con un altro computer per un repository aperto, o per quello che si sta clonando. Niente se non se ne
    /// sta clonando nessuno.
    pub(crate) async fn transferring(
        &self,
        id: Option<&RepositoryId>,
    ) -> Result<Option<Arc<NetworkSlot>>, OperationError> {
        let repository = match id {
            Some(id) => self.repository(id).await?,
            None => match self.cloning.repository() {
                Some(id) => self.repositories.get(&id)?,
                None => return Ok(None),
            },
        };
        Ok(Some(Arc::clone(repository.network())))
    }

    /// Git con cui modificare un repository, e ciò che l'utente ha approvato.
    async fn approved_git(
        &self,
        repository: &OpenRepository,
    ) -> Result<(ChangingGit, Approvals), OperationError> {
        let programs = read_programs(self.git().await?, repository.layout()).await?;
        let needed = Approvals::needed_for(&programs.list);
        let approvals = if needed.is_empty() && !programs.can_change() {
            // Quasi sempre: non c'è nulla da chiedere, e non serve cercarlo.
            Approvals::default()
        } else {
            let approvals = self.settings.approvals(repository.layout()).await?;
            approvals.unwrap_or_default()
        };
        if !approvals.cover(&needed) {
            return Err(OperationError::new(
                ErrorCode::ProgramsNotTrusted,
                "the repository runs programs that the user has not approved",
            ));
        }
        let consent = Arc::new(approvals.clone());
        let git = self.git().await?;
        let git = git.for_changes(repository.layout(), &programs, consent);
        Ok((git, approvals))
    }

    /// Programmi che git può avviare lavorando sul repository.
    pub(crate) async fn programs(
        &self,
        repository: &OpenRepository,
    ) -> Result<Vec<Program>, OperationError> {
        let read = read_programs(self.git().await?, repository.layout());
        Ok(repository.queue().run(Risk::Read, read).await?.list)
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

    /// Vero se git può chiedere a Talea ciò che gli serve per collegarsi.
    pub(crate) fn can_answer_git(&self) -> bool {
        self.askpass.is_some()
    }

    /// Account che l'utente ha scritto rispondendo a git.
    pub(crate) fn known_accounts(&self) -> &KnownAccounts {
        &self.accounts.known
    }

    /// Account collegati ai servizi.
    pub(crate) fn accounts(&self) -> &Arc<Accounts> {
        &self.accounts.connected
    }

    pub(crate) fn browser(&self) -> &Browser {
        &self.browser
    }

    pub(crate) fn cloning(&self) -> &CloneSlot {
        &self.cloning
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
}
