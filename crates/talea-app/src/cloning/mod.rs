//! Clone: il repository di un altro computer, in una cartella nuova.

mod new_folder;
mod slot;

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{
    ErrorCode, FirstFiles, OperationError, ReferenceName, RemoteAddress, Repository, RepositoryId,
    RepositoryLayout,
};
use talea_git::{
    ObjectFormat, RemoteHead, add_remote, create_repository, read_head, read_name_for_remote,
    read_references, start_from, wait_for_first_commit,
};

use self::new_folder::NewFolder;
pub use self::slot::CloneSlot;
use crate::addresses;
use crate::changes::ChangeTurn;
use crate::network::{ChosenRemote, NetworkTask, NetworkTurn};
use crate::settings::Approvals;
use crate::state::AppState;

/// Repository appena scaricato, e aperto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Cloned {
    pub repository: Repository,
    pub files: FirstFiles,
}

/// Se non arriva in fondo non resta nulla, a meno che nel frattempo qualcuno non abbia messo altro nella cartella.
pub async fn clone_repository(
    state: &AppState,
    address: RemoteAddress,
    folder: PathBuf,
    operation: &'static str,
) -> Result<Cloned, OperationError> {
    let running = state.cloning().begin()?;
    let access = state.folder_access();
    let folder = access.resolve_new(folder).await?;
    let address = &addresses::accept(state, address, &folder).await?;
    let folder = NewFolder::prepare(folder)?;
    let created = create(state, &folder, ObjectFormat::Sha1).await;
    let repository = match created {
        Ok(repository) => repository,
        Err(error) => {
            folder.remove().await;
            return Err(error);
        }
    };
    let id = repository.id.clone();
    running.is_about(id.clone());
    let cloning = Cloning {
        state,
        id: &id,
        folder: &folder,
        operation,
    };
    match cloning.download(address).await {
        Ok(files) => {
            if let Err(error) = state.settings().remember(&repository).await {
                tracing::warn!(%error, "the recent repositories were not updated");
            }
            Ok(Cloned { repository, files })
        }
        Err(error) => {
            state.repositories().forget(&id);
            folder.remove().await;
            Err(error)
        }
    }
}

async fn create(
    state: &AppState,
    folder: &NewFolder,
    format: ObjectFormat,
) -> Result<Repository, OperationError> {
    create_repository(state.git().await?, folder.path(), format).await?;
    let git_dir = folder.git_dir();
    let layout = RepositoryLayout::WorkTree {
        work_tree: folder.path().to_owned(),
        common_dir: git_dir.clone(),
        git_dir,
    };
    let layout = state.folder_access().resolve_layout(layout).await?;
    let repository = Repository::new(layout).ok_or_else(|| {
        let detail = "the repository path is not valid Unicode";
        OperationError::new(ErrorCode::PathNotFound, detail)
    })?;
    state.repositories().add(repository.clone());
    Ok(repository)
}

struct Cloning<'a> {
    state: &'a AppState,
    id: &'a RepositoryId,
    folder: &'a NewFolder,
    operation: &'static str,
}

impl Cloning<'_> {
    async fn download(&self, address: &RemoteAddress) -> Result<FirstFiles, OperationError> {
        let remote = self.add_remote(address).await?;
        let task = NetworkTask {
            operation: self.operation,
            remote: remote.to_string(),
            is_automatic: false,
        };
        let network = self.state.connect(self.id, task).await?.ok_or_else(|| {
            let detail = "another transfer is in progress";
            OperationError::new(ErrorCode::RepositoryBusy, detail)
        })?;
        self.state.cloning().stop_if_asked()?;
        let head = network.read_head_of(remote.as_str()).await?;
        if head.format() == Some(ObjectFormat::Sha256) {
            self.folder.clear().await?;
            create(self.state, self.folder, ObjectFormat::Sha256).await?;
            self.add_remote(address).await?;
        }
        network.fetch_everything(remote.as_str()).await?;
        self.state.cloning().stop_if_asked()?;
        self.remember_use(&remote).await;
        // La storia è arrivata tutta: ciò che non riesce adesso non deve far sparire ciò che l'utente ha aspettato.
        let started = self.start_working(&network, &remote, &head, address).await;
        Ok(started.unwrap_or_else(|error| {
            let reason = error.detail;
            tracing::warn!(reason, "the files of a clone were not written");
            FirstFiles::Missing { reason }
        }))
    }

    async fn add_remote(&self, address: &RemoteAddress) -> Result<ReferenceName, OperationError> {
        let repository = self.state.repository(self.id).await?;
        // Gli hook che si trovano già lì li ha scelti l'utente, con il suo modello dei repository nuovi: dal remoto non è
        // ancora arrivato nulla.
        let programs = self.state.programs(&repository).await?;
        let own = Approvals::needed_for(&programs);
        if !own.is_empty() {
            let settings = self.state.settings();
            settings.trust(repository.layout(), own).await?;
        }
        let turn = self.state.change(self.id).await?;
        let (git, layout) = (turn.git(), turn.layout());
        let name = read_name_for_remote(git.reader(), layout).await?;
        add_remote(git, layout, &name, address).await?;
        drop(turn);
        addresses::approve(self.state, self.id, &name, address).await?;
        Ok(name)
    }

    /// L'utente sta usando questo remoto: Talea può chiedergli da sé se c'è qualcosa di nuovo.
    async fn remember_use(&self, remote: &ReferenceName) {
        match ChosenRemote::find(self.state, self.id, Some(remote.as_str())).await {
            Ok(remote) => remote.remember(self.state).await,
            Err(error) => tracing::warn!(%error, "the use of a remote was not remembered"),
        }
    }

    async fn start_working(
        &self,
        network: &NetworkTurn,
        remote: &ReferenceName,
        head: &RemoteHead,
        address: &RemoteAddress,
    ) -> Result<FirstFiles, OperationError> {
        let turn = self.state.change(self.id).await?;
        let (git, layout) = (turn.git(), turn.layout());
        if let Some(head) = start_from(git, layout, remote, head).await? {
            return network.write_first_files(&head).await;
        }
        let known = read_references(git.reader(), layout).await?;
        if known.remote_branches.is_empty()
            && let Some(branch) = choose_first_branch(&turn, network, address).await?
        {
            wait_for_first_commit(git, layout, remote, &branch).await?;
        }
        Ok(FirstFiles::Written)
    }
}

/// Branch in cui mettere il primo commit di un remoto vuoto: quello che propone lui, o quello che git sceglie da sé.
async fn choose_first_branch(
    turn: &ChangeTurn,
    network: &NetworkTurn,
    address: &RemoteAddress,
) -> Result<Option<ReferenceName>, OperationError> {
    match network.read_waiting_branch(address).await {
        Ok(Some(branch)) => return Ok(Some(branch)),
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, "an empty remote did not say where to start"),
    }
    let head = read_head(turn.git().reader(), turn.layout()).await?;
    Ok(head.branch().and_then(ReferenceName::parse))
}
