//! Lavoro in rete: un comando alla volta per repository, che si può seguire e fermare.
//!
//! Non occupa il turno di chi modifica: mentre si scarica si può continuare a lavorare.

mod accounts;
mod askpass;
mod chosen_remote;
mod desk;
mod prompt;
mod slot;

use std::path::Path;
use std::sync::Arc;

use talea_core::{ErrorCode, OperationError, RepositoryLayout};
use talea_git::{
    ChangingGit, GitError, Network, Questions, fetch, forget_account, has_keychain,
    read_silent_ssh, tidy_up,
};

pub use self::accounts::KnownAccounts;
use self::askpass::QuestionChannel;
pub use self::askpass::ask_for_git;
pub use self::chosen_remote::ChosenRemote;
use self::desk::{QuestionDesk, UsedAccount};
use self::slot::Occupied;
pub use self::slot::{NetworkActivity, NetworkSlot, NetworkTask};
use crate::open_repositories::OpenRepository;

/// Turno per parlare con un altro computer per conto di un repository.
#[derive(Debug)]
pub struct NetworkTurn {
    repository: Arc<OpenRepository>,
    git: ChangingGit,
    network: Network,
    desk: Arc<QuestionDesk>,
    known: Arc<KnownAccounts>,
    /// Si chiude prima di cedere il posto.
    _channel: Option<QuestionChannel>,
    _occupied: Occupied,
}

impl NetworkTurn {
    /// Niente se è un lavoro automatico e il posto è occupato. `askpass` è l'eseguibile di Talea, con cui git le fa le
    /// sue domande.
    pub async fn begin(
        repository: Arc<OpenRepository>,
        git: ChangingGit,
        task: NetworkTask,
        known: Arc<KnownAccounts>,
        askpass: Option<&Path>,
    ) -> Result<Option<Self>, OperationError> {
        let layout = repository.layout();
        let is_automatic = task.is_automatic;
        let has_keychain = has_keychain(git.reader(), layout).await?;
        let desk = Arc::new(QuestionDesk::new(Arc::clone(&known), has_keychain));
        let slot = Arc::clone(repository.network());
        let Some(occupied) = slot.occupy(task, Arc::clone(&desk)).await else {
            return Ok(None);
        };
        let (channel, questions) = if let Some(program) = askpass.filter(|_| !is_automatic) {
            let channel = QuestionChannel::open(Arc::clone(&desk))
                .map_err(|error| OperationError::new(ErrorCode::Internal, error.to_string()))?;
            let questions = Questions::AskedBy {
                program: program.to_owned(),
                variables: channel.variables(),
            };
            (Some(channel), questions)
        } else {
            let ssh = read_silent_ssh(git.reader(), layout).await?;
            (None, Questions::Unanswered { ssh })
        };
        let network = Network::new(
            occupied.interruption.clone(),
            occupied.progress.clone(),
            questions,
        );
        Ok(Some(Self {
            repository,
            git,
            network,
            desk,
            known,
            _channel: channel,
            _occupied: occupied,
        }))
    }

    fn layout(&self) -> &RepositoryLayout {
        self.repository.layout()
    }

    /// Scarica ciò che c'è di nuovo in un remoto.
    pub async fn fetch(&self, remote: &str) -> Result<(), OperationError> {
        let fetching = fetch(&self.git, self.layout(), remote, &self.network);
        self.run(fetching).await?;
        self.tidy_up_later();
        Ok(())
    }

    /// Riordina i dati ricevuti, senza far aspettare nessuno.
    fn tidy_up_later(&self) {
        let (repository, git) = (Arc::clone(&self.repository), self.git.clone());
        tokio::spawn(async move {
            if let Err(error) = tidy_up(&git, repository.layout()).await {
                tracing::warn!(%error, "the data of the repository were not tidied up");
            }
        });
    }

    /// Esegue un comando in rete. Se è riuscito ricorda con quale account, o lo dimentica se l'utente lo ha chiesto.
    async fn run<T>(
        &self,
        work: impl Future<Output = Result<T, GitError>>,
    ) -> Result<T, OperationError> {
        let outcome = work.await;
        for given in self.desk.used() {
            match &outcome {
                Ok(_) => self.settle(given).await,
                Err(GitError::AccessDenied { .. }) => self.known.forget(&given.place),
                Err(_) => {}
            }
        }
        Ok(outcome?)
    }

    async fn settle(&self, given: UsedAccount) {
        let UsedAccount {
            place,
            account,
            is_kept,
            is_new,
        } = given;
        let address = place.address().filter(|_| self.desk.has_keychain());
        match address {
            _ if !is_new => {}
            // Git lo ha già messo nel portachiavi da sé.
            Some(address) if !is_kept => {
                let (user, password) = (&account.user, &account.password);
                let forgotten = forget_account(&self.git, self.layout(), address, user, password);
                if let Err(error) = forgotten.await {
                    tracing::warn!(%error, "the keychain may still know an account");
                }
            }
            None if is_kept => self.known.remember(place, account),
            _ => {}
        }
    }
}
