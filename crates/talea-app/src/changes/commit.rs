//! Creazione di un commit, con ciò che serve per annullarla.

use std::sync::{MutexGuard, PoisonError};

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{
    ChosenFiles, CommitId, CommitMessage, ErrorCode, Head, OperationError, RepositoryPath,
};
use talea_git::{
    CommitAnswer, Movement, amend_commit, create_commit, read_commit, read_head, read_movements,
    read_paused, read_status, stage_files, unstage_files,
};
use tokio_util::sync::CancellationToken;

use super::ChangeTurn;
use super::loose::LooseChanges;
use crate::open_repositories::OpenRepository;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Com'è andato un commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommitOutcome {
    Created {
        commit: CommitId,
    },
    /// Un hook del repository lo ha rifiutato, di solito spiegando perché.
    Refused {
        output: String,
    },
    NothingStaged,
}

/// Commit da creare.
#[derive(Debug)]
pub enum NewCommit {
    /// `files` si mettono in stage prima, e solo se è vuoto: servono a registrare tutto con un gesto.
    Next { files: Vec<RepositoryPath> },
    /// Sostituisce l'ultimo.
    Amended,
}

pub async fn commit_changes(
    turn: &ChangeTurn,
    message: CommitMessage,
    new: NewCommit,
) -> Result<CommitOutcome, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let paused = read_paused(git.reader(), layout).await?;
    if paused.as_ref().is_some_and(|it| !it.allows_commits()) {
        // Il commit concluderebbe anche l'operazione in pausa: quello è un altro gesto.
        return Err(OperationError::new(
            ErrorCode::OperationPaused,
            "the paused operation must be completed or abandoned first",
        ));
    }
    let before = read_head(git.reader(), layout).await?;
    let staged = match &new {
        NewCommit::Next { files } => stage_everything(turn, files.clone()).await?,
        NewCommit::Amended => None,
    };
    let loose = LooseChanges::keep(turn).await?;
    let interruption = turn.repository().interruptible();
    let answer = match &new {
        NewCommit::Next { .. } => create_commit(git, layout, &message, &interruption.token).await,
        NewCommit::Amended => amend_commit(git, layout, &message, &interruption.token).await,
    };
    drop(interruption);
    // In quest'ordine: un commit creato intanto dal terminale si trova fra gli spostamenti. Letto per ultimo
    // sembrerebbe di Talea, e annullando il suo messaggio andrebbe perso.
    let after = read_head(git.reader(), layout).await?;
    let movements = match before.commit() {
        // Se git non se ne ricorda non c'è modo di sapere chi ha creato un commit: di solito Talea.
        Some(before) => read_movements(git.reader(), layout, before)
            .await
            .ok()
            .flatten(),
        None => None,
    };
    let movements = movements.unwrap_or_default();
    // Conta dove si trova il branch: un'interruzione può arrivare a commit già creato, mentre lavora un
    // hook che non può più rifiutarlo. O quello può averlo creato qualcun altro, proprio adesso.
    let is_own = |movement: &Movement| movement.is_commit(message.subject());
    let is_created = matches!(answer, Ok(CommitAnswer::Created))
        || movements.is_empty()
        || movements.iter().any(is_own);
    // Il suo: se intanto ne è arrivato un altro la testa è su quello. Un hook può averlo corretto, titolo compreso.
    let own = movements.iter().rposition(is_own).map(|own| {
        let corrected = movements.iter().skip(own);
        corrected
            .enumerate()
            .take_while(|(later, it)| *later == 0 || it.is_correction())
    });
    let own = own.and_then(Iterator::last).map(|(_, own)| own.to);
    let created = own.or(after.commit());
    let mut created = created.filter(|_| after != before && is_created);
    if let Some(now) = after.commit()
        && created.is_some_and(|created| created != now)
        && is_only_one(turn, now, &before, &new).await
    {
        // Un hook lo ha sostituito con un altro: conta quello che c'è al suo posto.
        created = Some(now);
    }
    let Some(commit) = created else {
        loose.put_missing_back(turn).await;
        if let Some(files) = &staged {
            put_back(turn, files).await;
        }
        return match answer? {
            CommitAnswer::Refused { output } => Ok(CommitOutcome::Refused { output }),
            CommitAnswer::NothingStaged => Ok(CommitOutcome::NothingStaged),
            CommitAnswer::Created => Err(OperationError::new(
                ErrorCode::Internal,
                "git created a commit, but the branch did not move",
            )),
        };
    };
    let is_alone = after.commit() == Some(commit)
        && (movements.len() == 1 || is_only_one(turn, commit, &before, &new).await);
    if paused.is_some() || !is_alone {
        // Per tornare indietro da un'operazione in pausa la si abbandona, e il branch torna a prima di cominciare.
        return Ok(CommitOutcome::Created { commit });
    }
    let subject = message.subject().to_owned();
    let label = match new {
        NewCommit::Next { .. } => UndoLabel::Commit { subject },
        NewCommit::Amended => UndoLabel::Amend { subject },
    };
    let back = Inverse::MoveHead {
        from: after,
        to: before.commit(),
        was_stage_empty: staged.is_some(),
    };
    let step = UndoStep::new(label, vec![back]).with_message(message);
    turn.journal().record(step);
    Ok(CommitOutcome::Created { commit })
}

/// Vero se il branch è andato avanti di quel commit soltanto. Un hook può averlo corretto, ma il posto è lo stesso. Se
/// invece ne ha creato uno qualcun altro, annullando se ne andrebbe anche il suo.
async fn is_only_one(turn: &ChangeTurn, commit: CommitId, before: &Head, new: &NewCommit) -> bool {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let Some(known) = before.commit() else {
        return true;
    };
    let expected = match new {
        NewCommit::Next { .. } => Ok(vec![known]),
        NewCommit::Amended => read_commit(git, layout, known).await.map(|it| it.parents),
    };
    match (expected, read_commit(git, layout, commit).await) {
        (Ok(expected), Ok(created)) => created.parents == expected,
        (Err(error), _) | (_, Err(error)) => {
            tracing::warn!(%error, "the new commit cannot be undone: its parents are not known");
            false
        }
    }
}

/// Mette in stage i file, se ce ne sono. Restituisce quelli da togliere se il commit non riesce.
async fn stage_everything(
    turn: &ChangeTurn,
    files: Vec<RepositoryPath>,
) -> Result<Option<ChosenFiles>, OperationError> {
    let Ok(files) = ChosenFiles::try_from(files) else {
        return Ok(None);
    };
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    if !status.conflicted.is_empty() {
        // Metterli in stage li darebbe per risolti, con i segni di entrambe le versioni.
        let detail = "some files are still in conflict";
        return Err(OperationError::new(ErrorCode::ConflictsLeft, detail));
    }
    if !status.staged.is_empty() {
        return Err(OperationError::new(
            ErrorCode::FilesChanged,
            "something was staged in the meantime",
        ));
    }
    stage_files(git, layout, &files).await?;
    Ok(Some(files))
}

/// Toglie dallo stage i file di un commit non riuscito: correggendoli e riprovando deve entrare la
/// versione nuova, non quella rifiutata.
async fn put_back(turn: &ChangeTurn, files: &ChosenFiles) {
    // All'utente interessa perché il commit non è riuscito, non questo.
    if let Err(error) = unstage_files(turn.git(), turn.layout(), files).await {
        tracing::warn!(%error, "the files of the failed commit are still staged");
    }
}

/// Commit in corso, che l'utente può fermare. Finisce quando questo valore viene abbandonato.
#[derive(Debug)]
pub struct Interruptible<'a> {
    pub token: CancellationToken,
    repository: &'a OpenRepository,
}

impl OpenRepository {
    pub(super) fn interruptible(&self) -> Interruptible<'_> {
        let token = CancellationToken::new();
        self.set_interruption(Some(token.clone()));
        Interruptible {
            token,
            repository: self,
        }
    }

    fn set_interruption(&self, token: Option<CancellationToken>) {
        *self.current_interruption() = token;
    }

    /// Ferma il commit in corso, se c'è.
    pub(crate) fn interrupt(&self) {
        if let Some(token) = &*self.current_interruption() {
            token.cancel();
        }
    }

    fn current_interruption(&self) -> MutexGuard<'_, Option<CancellationToken>> {
        // Dentro c'è un solo valore, sempre valido.
        let current = self.interruption().lock();
        current.unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Interruptible<'_> {
    fn drop(&mut self) {
        self.repository.set_interruption(None);
    }
}
