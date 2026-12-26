//! Modifiche che si possono annullare.

use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{CommitMessage, Head, PausedOperation, RepositoryLayout};
use talea_git::{Git, GitError, read_head, read_paused};

use super::{Inverse, UndoLabel};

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
    /// Per le scelte sui conflitti, l'unica situazione in cui hanno senso.
    moment: Option<Moment>,
}

/// A che punto è il repository. Cambia quando un'operazione in pausa va avanti o finisce, anche se lo fa un
/// altro programma: un conflitto con lo stesso nome sarebbe allora un altro conflitto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    paused: Option<PausedOperation>,
    head: Head,
}

impl Moment {
    pub async fn now(git: &Git, layout: &RepositoryLayout) -> Result<Self, GitError> {
        let (paused, head) = tokio::try_join!(read_paused(git, layout), read_head(git, layout))?;
        Ok(Self { paused, head })
    }
}

impl UndoStep {
    pub fn new(label: UndoLabel, actions: Vec<Inverse>) -> Self {
        Self {
            label,
            message: None,
            actions,
            moment: None,
        }
    }

    /// Passo che fa scomparire un commit con questo messaggio.
    #[must_use]
    pub fn with_message(self, message: CommitMessage) -> Self {
        Self {
            message: Some(message),
            ..self
        }
    }

    /// Passo che vale solo finché il repository resta a questo punto.
    pub fn at(moment: Moment, label: UndoLabel, actions: Vec<Inverse>) -> Self {
        Self {
            moment: Some(moment),
            ..Self::new(label, actions)
        }
    }

    pub fn is_about_a_conflict(&self) -> bool {
        self.moment.is_some()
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

    /// Che cosa si annullerebbe adesso. Le scelte su conflitti che non ci sono più si dimenticano.
    pub async fn last(
        &self,
        git: &Git,
        layout: &RepositoryLayout,
    ) -> Result<Option<UndoStep>, GitError> {
        if self.peek().is_some_and(|step| step.is_about_a_conflict()) {
            let now = Moment::now(git, layout).await?;
            self.lock()
                .retain(|step| step.moment.as_ref().is_none_or(|moment| *moment == now));
        }
        Ok(self.peek())
    }

    fn peek(&self) -> Option<UndoStep> {
        self.lock().last().cloned()
    }

    /// Dimentica l'ultimo passo, ormai annullato.
    pub fn remove_last(&self) {
        self.lock().pop();
    }

    /// Dimentica le scelte sui conflitti di un'operazione finita: da qui in poi si annulla tutta insieme.
    pub fn forget_conflicts(&self) {
        self.lock().retain(|step| !step.is_about_a_conflict());
    }

    fn lock(&self) -> MutexGuard<'_, Vec<UndoStep>> {
        // Con il blocco attivo si tocca solo l'elenco, un'operazione alla volta.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use talea_core::Head;

    use super::{MOST_STEPS, Moment, UndoJournal, UndoLabel, UndoStep};

    fn step(files: usize) -> UndoStep {
        UndoStep::new(UndoLabel::Discard { files }, Vec::new())
    }

    fn labels(journal: &UndoJournal) -> Vec<UndoLabel> {
        journal
            .lock()
            .iter()
            .map(|step| step.label.clone())
            .collect()
    }

    #[test]
    fn only_the_last_steps_are_remembered() {
        let journal = UndoJournal::default();
        assert!(journal.peek().is_none());
        for files in 0..=MOST_STEPS {
            journal.record(step(files));
        }
        let expected = (1..=MOST_STEPS).map(|files| UndoLabel::Discard { files });
        assert_eq!(labels(&journal), expected.collect::<Vec<_>>());
    }

    #[test]
    fn choices_about_conflicts_are_forgotten_wherever_they_are() {
        let journal = UndoJournal::default();
        let moment = Moment {
            paused: None,
            head: Head::Unborn {
                name: "main".to_owned(),
            },
        };
        let label = UndoLabel::ConflictResolved {
            path: "a".to_owned(),
        };
        journal.record(step(1));
        journal.record(UndoStep::at(moment, label, Vec::new()));
        journal.record(step(2));
        journal.forget_conflicts();
        let expected = [1, 2].map(|files| UndoLabel::Discard { files });
        assert_eq!(labels(&journal), expected);
    }
}
