//! Lavoro in rete: un comando alla volta per repository, che si può seguire e fermare.
//!
//! Non occupa il turno di chi modifica: mentre si scarica si può continuare a lavorare.

mod accounts;
mod askpass;
mod chosen_remote;
mod desk;
mod first_time;
mod keychain;
mod other_keychains;
mod prompt;
mod slot;

use std::path::Path;
use std::sync::Arc;

use talea_core::{
    CommitId, ErrorCode, OperationError, ReferenceName, RepositoryLayout, Transfer, TransferPhase,
};
use talea_git::{
    AccountVerdict, Arrived, Assistant, ChangingGit, Followed, GitError, Keychains, Network, Push,
    PushAnswer, Questions, check_kept_apart, check_own_folder, fetch, fetch_branch, fetch_commits,
    fetch_followed, is_in_remote, read_silent_ssh, tidy_up,
};

pub use self::accounts::{Account, AccountSources, KnownAccounts};
use self::askpass::QuestionChannel;
pub use self::askpass::ask_for_git;
pub use self::chosen_remote::{ChosenRemote, NamedBy};
use self::desk::QuestionDesk;
use self::other_keychains::OtherKeychains;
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
    /// Si chiude prima di cedere il posto.
    _channel: Option<QuestionChannel>,
    occupied: Occupied,
}

impl NetworkTurn {
    /// Niente se è un lavoro automatico e il posto è occupato. `askpass` è l'eseguibile di Talea, con cui git le fa le
    /// sue domande.
    pub async fn begin(
        repository: Arc<OpenRepository>,
        git: ChangingGit,
        task: NetworkTask,
        accounts: AccountSources,
        askpass: Option<&Path>,
    ) -> Result<Option<Self>, OperationError> {
        let layout = repository.layout();
        let (remote, is_automatic) = (task.remote.clone(), task.is_automatic);
        let keychains = Keychains::read(git.reader(), layout).await?;
        // Dove il servizio divide il server con altri l'account collegato non passa da git, che non saprebbe tenerlo in
        // una cartella: basta un rinvio, o una riga in un progetto da clonare, perché lo consegni alla pagina di un
        // altro.
        let servers = accounts.connected.servers().await;
        let servers = servers
            .into_iter()
            .filter(|server| !server.shares_its_host());
        let servers: Vec<_> = servers.collect();
        let others = OtherKeychains::new(Arc::clone(&repository), git.clone());
        let desk = QuestionDesk::new(accounts, keychains, is_automatic);
        let desk = Arc::new(desk.alone_at(servers.clone(), others));
        let slot = Arc::clone(repository.network());
        let Some(occupied) = slot.occupy(task, Arc::clone(&desk)).await else {
            return Ok(None);
        };
        // Solo ora: chi occupava il posto può averne scaricati altri.
        let known = check_kept_apart(git.reader(), layout).await?;
        check_own_folder(git.reader(), layout, &remote).await?;
        let channel = askpass.map(|_| QuestionChannel::open(Arc::clone(&desk)));
        let channel = channel
            .transpose()
            .map_err(|error| OperationError::new(ErrorCode::Internal, error.to_string()))?;
        let assistant = askpass
            .zip(channel.as_ref())
            .map(|(program, channel)| Assistant {
                program: program.to_owned(),
                variables: channel.variables(),
                known_servers: servers.iter().map(ToString::to_string).collect(),
            });
        let questions = match assistant {
            Some(assistant) if !is_automatic => Questions::AskedBy(assistant),
            assistant => Questions::Unanswered {
                ssh: read_silent_ssh(git.reader(), layout).await?,
                assistant,
            },
        };
        let network = Network::new(
            occupied.interruption.clone(),
            occupied.progress.clone(),
            questions,
        );
        let network = network.knowing(known, Arc::clone(repository.network().remote_names()));
        Ok(Some(Self {
            repository,
            git,
            network,
            desk,
            _channel: channel,
            occupied,
        }))
    }

    pub fn git(&self) -> &ChangingGit {
        &self.git
    }

    pub fn layout(&self) -> &RepositoryLayout {
        self.repository.layout()
    }

    /// Scarica ciò che c'è di nuovo in un remoto.
    pub async fn fetch(&self, remote: &str) -> Result<(), OperationError> {
        let fetching = fetch(&self.git, self.layout(), remote, &self.network);
        self.run(fetching).await?;
        self.tidy_up_later(None);
        Ok(())
    }

    /// Come [`Self::fetch`], e dice a che commit si trova adesso il branch seguito. Niente se nel remoto non c'è più:
    /// dell'ultimo che si conosceva non ci si fida, perché il disco può aver dato il suo nome a un altro.
    pub async fn fetch_followed(
        &self,
        remote: &str,
        followed: &Followed,
    ) -> Result<Option<CommitId>, OperationError> {
        let fetching = fetch_followed(&self.git, self.layout(), remote, followed, &self.network);
        let arrived = self.run(fetching).await?;
        let commit = arrived.as_ref().map(|arrived| arrived.commit);
        self.tidy_up_later(arrived);
        Ok(commit)
    }

    /// Scarica un solo branch, e dice a che commit si trova adesso. Niente se nel remoto non c'è più.
    pub async fn fetch_branch(
        &self,
        remote: &str,
        name: &ReferenceName,
    ) -> Result<Option<CommitId>, OperationError> {
        let fetching = fetch_branch(&self.git, self.layout(), remote, name, &self.network);
        self.run(fetching).await
    }

    /// Scarica dei commit precisi da un remoto, o da un indirizzo. Nessun branch cambia.
    pub async fn fetch_commits(
        &self,
        place: &str,
        commits: &[CommitId],
    ) -> Result<(), OperationError> {
        let fetching = fetch_commits(&self.git, self.layout(), place, commits, &self.network);
        self.run(fetching).await
    }

    /// Vero se nel remoto c'è un branch, o un tag, con quel nome completo.
    pub async fn is_there(&self, remote: &str, name: &str) -> Result<bool, OperationError> {
        let asking = is_in_remote(&self.git, self.layout(), remote, name, &self.network);
        self.run(asking).await
    }

    pub async fn push(&self, remote: &str, push: &Push) -> Result<PushAnswer, OperationError> {
        let pushing = talea_git::push(&self.git, self.layout(), remote, push, &self.network);
        let answer = self.run(pushing).await?;
        if matches!(answer, PushAnswer::Sent(_) | PushAnswer::UpToDate) {
            let names = self.repository.network().remote_names();
            let remembering = names.remember_sent(self.git.reader(), self.layout(), remote, push);
            if let Err(error) = remembering.await {
                // Lo si saprà la prossima volta che si scarica.
                tracing::warn!(%error, "the name of the branch that was sent is not known");
            }
        }
        Ok(answer)
    }

    /// Da qui in poi non si parla più con l'altro computer: si unisce ciò che è arrivato. Il posto resta occupato fino
    /// alla fine, o partirebbe un altro pull.
    pub fn start_joining(&self) {
        self.show_phase(TransferPhase::Joining);
    }

    fn show_phase(&self, phase: TransferPhase) {
        self.occupied.progress.send_replace(Some(Transfer {
            phase,
            percent: None,
            bytes: None,
        }));
    }

    /// Riordina i dati ricevuti, senza far aspettare nessuno.
    fn tidy_up_later(&self, arrived: Option<Arrived>) {
        let (repository, git) = (Arc::clone(&self.repository), self.git.clone());
        tokio::spawn(async move {
            let layout = repository.layout();
            if let Some(arrived) = arrived
                && let Err(error) = arrived.forget_place(&git, layout).await
            {
                tracing::warn!(%error, "the reference to what arrived stays");
            }
            if let Err(error) = tidy_up(&git, layout).await {
                tracing::warn!(%error, "the data of the repository were not tidied up");
            }
        });
    }

    /// Esegue un comando in rete. Alla fine toglie dal portachiavi gli account che l'utente non vuole conservare: anche
    /// se non è riuscito, perché può essersi fermato dopo che git ce li aveva messi. Chi ha chiesto l'operazione può
    /// andarsene, ma questa arriva comunque in fondo.
    async fn run<T>(
        &self,
        work: impl Future<Output = Result<T, GitError>>,
    ) -> Result<T, OperationError> {
        let outcome = work.await;
        let is_kept_somewhere = self.desk.has_keychains();
        let unwanted = self.desk.unwanted().into_iter();
        for account in unwanted.filter(|_| is_kept_somewhere) {
            let telling = account.tell(&self.git, self.layout(), AccountVerdict::Refused);
            if let Err(error) = telling.await {
                tracing::warn!(%error, "the keychain may still know an account");
            }
        }
        if matches!(outcome, Err(GitError::AccessDenied { .. })) {
            self.desk.forget_written();
        }
        Ok(outcome?)
    }
}
