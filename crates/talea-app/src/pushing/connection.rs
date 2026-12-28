//! Un invio verso un remoto, e che cosa fare se non lo accetta.

use talea_core::{
    CommitId, ErrorCode, OperationError, Remote, RemoteDifference, RemotePlace, RepositoryId,
    RepositoryLayout,
};
use talea_git::{
    Git, Push, PushAnswer, Sent, is_own_rewrite, read_followed, read_missing_from,
    remember_destination, track_remote_branch,
};

use super::PushOutcome;
use crate::network::{ChosenRemote, NamedBy, NetworkTask, NetworkTurn};
use crate::state::AppState;

/// Che cosa si invia, e dove.
#[derive(Debug, Clone)]
pub struct Sending {
    /// Branch locale.
    pub branch: String,
    pub to: RemotePlace,
}

/// Collegamento con il remoto a cui si invia.
#[derive(Debug)]
pub struct Connection {
    network: NetworkTurn,
    remote: String,
}

/// Un remoto a cui si vuole inviare.
#[derive(Debug)]
pub enum Destination {
    Open(Box<Connection>),
    /// Prima l'utente deve vedere a quali indirizzi va ciò che invia.
    Unconfirmed(Remote),
}

impl Connection {
    /// `operation` è il nome di quella che l'utente ha chiesto.
    pub async fn open(
        state: &AppState,
        id: &RepositoryId,
        remote: &str,
        named_by: NamedBy,
        operation: &'static str,
    ) -> Result<Destination, OperationError> {
        let remote = ChosenRemote::find(state, id, Some(remote)).await?;
        if let Some(remote) = remote.unconfirmed(state, named_by).await? {
            return Ok(Destination::Unconfirmed(remote));
        }
        let task = NetworkTask {
            operation,
            remote: remote.name().to_owned(),
            is_automatic: false,
        };
        let network = state.connect(id, task).await?.ok_or_else(|| {
            let detail = "another transfer is in progress";
            OperationError::new(ErrorCode::RepositoryBusy, detail)
        })?;
        remote.remember_sending(state).await;
        Ok(Destination::Open(Box::new(Self {
            network,
            remote: remote.name().to_owned(),
        })))
    }

    pub fn network(&self) -> &NetworkTurn {
        &self.network
    }

    pub async fn push(&self, push: &Push) -> Result<PushAnswer, OperationError> {
        self.network.push(&self.remote, push).await
    }

    /// Invia un branch. Se il remoto non lo accetta guarda che cos'ha di nuovo: un collega può aver inviato proprio
    /// adesso.
    pub async fn send(&self, sending: Sending, push: Push) -> Result<PushOutcome, OperationError> {
        let answer = self.push(&push).await?;
        let output = match answer {
            PushAnswer::Rejected { output } => Some(output),
            PushAnswer::Behind | PushAnswer::Changed => None,
            answer => return described(answer, sending.to),
        };
        let name = &sending.to.name;
        let found = self.network.fetch_branch(&self.remote, name).await?;
        let Some(commit) = found else {
            if let Some(output) = output {
                return Ok(PushOutcome::Rejected { output });
            }
            // Qualcuno l'ha eliminato: non c'è più nulla che si possa perdere.
            let new = Push::branch(&sending.branch, name);
            return described(self.push(&new).await?, sending.to);
        };
        let (git, layout) = (self.network.git().reader(), self.network.layout());
        let difference = read_difference(git, layout, sending, commit).await?;
        match output {
            Some(output) if difference.missing.total == 0 => Ok(PushOutcome::Rejected { output }),
            _ => Ok(PushOutcome::Behind { difference }),
        }
    }

    /// Dopo il primo invio in un posto scelto dall'utente. I commit ci sono già: se qualcosa non riesce, la prossima
    /// volta gli si chiede di nuovo dove.
    pub async fn remember(&self, sending: &Sending) {
        if let Err(error) = self.try_to_remember(sending).await {
            tracing::warn!(%error, "the chosen place was not remembered");
        }
    }

    async fn try_to_remember(&self, sending: &Sending) -> Result<(), OperationError> {
        let Sending { branch, to } = sending;
        let (git, layout) = (self.network.git(), self.network.layout());
        if to.name.as_str() != branch {
            remember_destination(git, layout, branch, to).await?;
        }
        if read_followed(git.reader(), layout, branch).await?.is_none() {
            track_remote_branch(git, layout, &self.remote, &to.name).await?;
            self.network.fetch_branch(&self.remote, &to.name).await?;
        }
        Ok(())
    }
}

/// `answer` non è un rifiuto da approfondire.
fn described(answer: PushAnswer, to: RemotePlace) -> Result<PushOutcome, OperationError> {
    match answer {
        PushAnswer::Sent(Sent { commits, tags }) => Ok(PushOutcome::Done { to, commits, tags }),
        PushAnswer::UpToDate => Ok(PushOutcome::UpToDate { to }),
        PushAnswer::Rejected { output } => Ok(PushOutcome::Rejected { output }),
        PushAnswer::Refused { output } => Ok(PushOutcome::Refused { output }),
        PushAnswer::Behind | PushAnswer::Changed => {
            let detail = format!("{} keeps changing", to.name);
            Err(OperationError::new(ErrorCode::FilesChanged, detail))
        }
    }
}

/// Che cosa contiene il remoto, a `commit`, e manca nel branch da inviare.
pub async fn read_difference(
    git: &Git,
    layout: &RepositoryLayout,
    sending: Sending,
    commit: CommitId,
) -> Result<RemoteDifference, OperationError> {
    let Sending { branch, to } = sending;
    let missing = read_missing_from(git, layout, &branch, commit).await?;
    let is_own_rewrite = is_own_rewrite(git, layout, &branch, commit, &missing).await?;
    Ok(RemoteDifference {
        branch,
        to,
        commit,
        missing,
        is_own_rewrite,
    })
}
