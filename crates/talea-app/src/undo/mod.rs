//! Annulla: come tornare a prima delle ultime modifiche.
//!
//! Vale per quelle fatte da questo processo, finché resta acceso. Ogni passo ricorda com'era il
//! repository prima e dopo: se nel frattempo è cambiato qualcosa proprio lì, non si torna indietro.

mod inverse;
mod label;

use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{CommitMessage, ErrorCode, OperationError};

pub use self::inverse::Inverse;
pub use self::label::UndoLabel;
use crate::changes::ChangeTurn;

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
/// più, e si dimenticano.
pub async fn undo_last(turn: &ChangeTurn) -> Result<UndoStep, OperationError> {
    let journal = turn.journal();
    let step = journal.take().ok_or_else(|| {
        OperationError::new(ErrorCode::NothingToUndo, "there is no change to undo")
    })?;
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
    for action in &step.actions {
        action.apply(turn).await?;
    }
    Ok(step)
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
