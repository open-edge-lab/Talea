//! Annulla: come tornare a prima delle ultime modifiche.
//!
//! Vale per quelle fatte da questo processo, finché resta acceso. Ogni passo ricorda com'era il
//! repository prima e dopo: se nel frattempo è cambiato qualcosa proprio lì, non si torna indietro.

mod inverse;
mod label;

use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{ChosenFiles, CommitMessage, ErrorCode, OperationError};
use talea_git::{Arrival, Rewrite, find_overwritten, read_paused, read_status};

pub use self::inverse::Inverse;
pub use self::label::UndoLabel;
use crate::changes::{ChangeTurn, LocalWork, Scope, attempt, changed_files, choose};

/// Passi che si ricordano. Più indietro di così nessuno torna un clic alla volta.
const MOST_STEPS: usize = 50;

/// Una modifica che si può annullare.
#[derive(Debug, Clone)]
pub struct UndoStep {
    pub label: UndoLabel,
    /// Messaggio di un commit che scompare: chi lo ha scritto vorrà ritrovarlo.
    pub message: Option<CommitMessage>,
    /// Da eseguire nell'ordine in cui sono scritte.
    pub actions: Vec<Inverse>,
}

impl UndoStep {
    pub fn new(label: UndoLabel, actions: Vec<Inverse>) -> Self {
        Self {
            label,
            message: None,
            actions,
        }
    }
}

/// Modifiche fatte su un repository aperto, dalla più vecchia.
#[derive(Debug, Default)]
pub struct UndoJournal(Mutex<Vec<UndoStep>>);

impl UndoJournal {
    pub fn record(&self, step: UndoStep) {
        let mut steps = self.lock();
        if steps.len() == MOST_STEPS {
            steps.remove(0);
        }
        steps.push(step);
    }

    /// Che cosa si annullerebbe adesso.
    pub fn next(&self) -> Option<UndoLabel> {
        self.lock().last().map(|step| step.label.clone())
    }

    fn take(&self) -> Option<UndoStep> {
        self.lock().pop()
    }

    /// Dimentica le scelte sui conflitti di un'operazione finita: da qui in poi si annulla tutta insieme.
    pub fn forget_conflicts(&self) {
        let mut steps = self.lock();
        while steps
            .last()
            .is_some_and(|step| step.label.is_about_a_conflict())
        {
            steps.pop();
        }
    }

    fn clear(&self) {
        self.lock().clear();
    }

    fn lock(&self) -> MutexGuard<'_, Vec<UndoStep>> {
        // Con il blocco attivo si tocca solo l'elenco, un'operazione alla volta.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Annulla l'ultima modifica e la restituisce.
///
/// Se non si può più, il repository è cambiato per mano di altri: anche i passi precedenti non valgono
/// più, e si dimenticano. Se invece qualcosa lo impedisce solo adesso, il passo resta e si può riprovare.
pub async fn undo_last(turn: &ChangeTurn) -> Result<UndoStep, OperationError> {
    let journal = turn.journal();
    let step = journal.take().ok_or_else(|| {
        OperationError::new(ErrorCode::NothingToUndo, "there is no change to undo")
    })?;
    let paused = read_paused(turn.git().reader(), turn.layout()).await?;
    if paused.is_some() && !step.label.is_about_a_conflict() {
        journal.record(step);
        return Err(OperationError::new(
            ErrorCode::OperationPaused,
            "the paused operation must be completed or abandoned first",
        ));
    }
    // Prima si controlla tutto, poi si comincia: fermarsi a metà sarebbe peggio che non partire.
    for action in &step.actions {
        if !action.is_possible(turn).await? {
            journal.clear();
            return Err(OperationError::new(
                ErrorCode::UndoNotPossible,
                format!("the repository changed after {:?}", step.label),
            ));
        }
    }
    match run(turn, &step.actions).await {
        Ok(()) => Ok(step),
        Err(error) => {
            journal.record(step);
            Err(error)
        }
    }
}

/// Esegue le azioni nell'ordine. Se una non riesce, per esempio perché un altro programma tiene aperto un
/// file, rimette tutto com'era prima di cominciare.
async fn run(turn: &ChangeTurn, actions: &[Inverse]) -> Result<(), OperationError> {
    let work = async {
        for action in actions {
            action.apply(turn).await?;
        }
        Ok::<_, OperationError>(Rewrite::Done)
    };
    let arrivals: Vec<_> = actions.iter().filter_map(Inverse::arrival).collect();
    let rewritten = actions.iter().filter_map(Inverse::files);
    let rewritten: Vec<_> = rewritten.flat_map(ChosenFiles::names).collect();
    if arrivals.is_empty() && rewritten.is_empty() {
        return work.await.map(drop);
    }
    let (git, layout) = (turn.git(), turn.layout());
    let status = read_status(git.reader(), layout).await?;
    if !status.conflicted.is_empty() {
        // Uno stage con dei conflitti non si può copiare: qui basta poter ripetere.
        return work.await.map(drop);
    }
    refuse_overwriting(turn, &arrivals, &rewritten).await?;
    let mut files = changed_files(&status);
    files.extend(rewritten);
    let now = match choose(files)? {
        Some(files) => Some(LocalWork::keep(turn, files, Scope::FilesAndStage).await?),
        None => None,
    };
    let done = attempt(turn, &status, &arrivals, work).await;
    if done.is_err()
        && let Some(now) = now
    {
        now.put_back(turn).await;
    }
    done.map(drop)
}

/// Rifiuta un ritorno che sovrascriverebbe dei file ignorati, che nessuno potrebbe restituire. Quelli che
/// il ritorno conosce già sono al sicuro.
async fn refuse_overwriting(
    turn: &ChangeTurn,
    arrivals: &[Arrival],
    known: &[&str],
) -> Result<(), OperationError> {
    let found = find_overwritten(turn.git().reader(), turn.layout(), arrivals).await?;
    let unknown = found.iter().filter(|name| !known.contains(&name.as_str()));
    let unknown: Vec<_> = unknown.cloned().collect();
    if unknown.is_empty() {
        return Ok(());
    }
    let detail = format!("these files would be overwritten: {}", unknown.join(", "));
    Err(OperationError::new(ErrorCode::UndoBlocked, detail))
}

#[cfg(test)]
mod tests {
    use super::{MOST_STEPS, UndoJournal, UndoLabel, UndoStep};

    #[test]
    fn only_the_last_steps_are_remembered() {
        let journal = UndoJournal::default();
        assert_eq!(journal.next(), None);
        let label = |files| UndoLabel::Discard { files };
        for files in 0..=MOST_STEPS {
            journal.record(UndoStep::new(label(files), Vec::new()));
        }
        assert_eq!(journal.next(), Some(label(MOST_STEPS)));
        let mut taken = Vec::new();
        while let Some(step) = journal.take() {
            taken.push(step.label);
        }
        assert_eq!(taken.len(), MOST_STEPS);
        assert_eq!(taken.last(), Some(&label(1)));
    }
}
