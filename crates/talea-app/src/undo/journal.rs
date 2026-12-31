//! Modifiche che si possono annullare.

use std::sync::{Mutex, MutexGuard, PoisonError};

use talea_core::{CommitMessage, Head, PausedOperation, RepositoryLayout};
use talea_git::{ConflictState, Git, GitError, read_head, read_paused};

use super::{Inverse, UndoLabel};

/// Passi che si ricordano. Più indietro di così nessuno torna un clic alla volta.
const MOST_STEPS: usize = 50;

/// Una modifica che si può annullare.
#[derive(Debug, Clone)]
pub struct UndoStep {
    /// Numero con cui lo conosce chi chiede di annullarlo. Lo assegna il registro.
    pub id: u64,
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

    /// Quello di una scelta su un conflitto.
    pub fn of(state: &ConflictState) -> Self {
        Self {
            paused: state.paused().cloned(),
            head: state.head().clone(),
        }
    }
}

impl UndoStep {
    pub fn new(label: UndoLabel, actions: Vec<Inverse>) -> Self {
        Self {
            id: 0,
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

    /// Vero se ha senso anche con un'operazione in pausa: per le scelte sui suoi conflitti, e per ciò che
    /// riguarda solo dei file, come uno scarto.
    fn fits_a_pause(&self) -> bool {
        let is_about_files = |action: &Inverse| matches!(action, Inverse::RestoreWork(_));
        self.is_about_a_conflict() || self.actions.iter().all(is_about_files)
    }
}

/// Modifiche fatte su un repository aperto, dalla più vecchia.
#[derive(Debug, Default)]
pub struct UndoJournal(Mutex<Steps>);

#[derive(Debug, Default)]
struct Steps {
    list: Vec<UndoStep>,
    /// Quanti se ne sono registrati in tutto.
    count: u64,
}

impl UndoJournal {
    pub fn record(&self, step: UndoStep) {
        let mut steps = self.lock();
        steps.count += 1;
        let step = UndoStep {
            id: steps.count,
            ..step
        };
        if steps.list.len() == MOST_STEPS {
            steps.list.remove(0);
        }
        steps.list.push(step);
    }

    /// Che cosa si può annullare adesso. Durante una pausa di solito nulla: prima va conclusa, o abbandonata.
    pub async fn next(
        &self,
        git: &Git,
        layout: &RepositoryLayout,
    ) -> Result<Option<UndoStep>, GitError> {
        let last = self.last(git, layout).await?;
        let is_possible = match &last {
            Some(step) if !step.fits_a_pause() => read_paused(git, layout).await?.is_none(),
            _ => true,
        };
        Ok(last.filter(|_| is_possible))
    }

    /// L'ultima modifica registrata. Le scelte su conflitti che non ci sono più si dimenticano.
    pub async fn last(
        &self,
        git: &Git,
        layout: &RepositoryLayout,
    ) -> Result<Option<UndoStep>, GitError> {
        if self.peek().is_some_and(|step| step.is_about_a_conflict()) {
            let now = Moment::now(git, layout).await?;
            let is_current = |step: &UndoStep| step.moment.as_ref().is_none_or(|it| *it == now);
            self.lock().list.retain(is_current);
        }
        Ok(self.peek())
    }

    fn peek(&self) -> Option<UndoStep> {
        self.lock().list.last().cloned()
    }

    /// Dimentica l'ultimo passo, ormai annullato.
    pub fn remove_last(&self) {
        self.lock().list.pop();
    }

    /// Dimentica le scelte sui conflitti di un'operazione finita: da qui in poi si annulla tutta insieme.
    pub fn forget_conflicts(&self) {
        let mut steps = self.lock();
        steps.list.retain(|step| !step.is_about_a_conflict());
    }

    fn lock(&self) -> MutexGuard<'_, Steps> {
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
            .list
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

    /// Un passo annullato non presta il suo numero a quello che prende il suo posto.
    #[test]
    fn every_step_has_its_own_number() {
        let journal = UndoJournal::default();
        journal.record(step(1));
        journal.record(step(2));
        assert_eq!(journal.peek().unwrap().id, 2);
        journal.remove_last();
        journal.record(step(3));
        assert_eq!(journal.peek().unwrap().id, 3);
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
