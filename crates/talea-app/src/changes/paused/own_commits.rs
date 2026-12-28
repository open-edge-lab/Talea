//! Commit che l'utente ha creato durante una pausa.

use talea_core::{CommitId, Head, PausedOperation};
use talea_git::{Replayed, count_own_commits, count_unreachable, read_movements};

use super::suspended::Suspended;
use crate::changes::ChangeTurn;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Commit creati dall'utente fra un passo e l'altro di un rebase: abbandonandolo non sono più in nessun branch.
pub struct OwnCommits {
    /// Manca se non si sa: gli elenchi del rebase può averli scritti chiunque.
    count: Option<u64>,
    start: Head,
    /// Dove si trovano.
    last: CommitId,
}

impl OwnCommits {
    /// Niente se non ce ne sono. Non sapere quanti sono non impedisce di abbandonare.
    pub async fn read(turn: &ChangeTurn, suspended: &Suspended) -> Option<Self> {
        let PausedOperation::Rebase { onto, .. } = suspended.paused else {
            return None;
        };
        let start = suspended.start.clone()?;
        let last = suspended.status.head.commit()?;
        let replayed = Replayed {
            start: start.commit()?,
            onto,
            head: last,
        };
        let count = count_own_commits(turn.git().reader(), turn.layout(), replayed).await;
        if let Err(error) = &count {
            tracing::warn!(%error, "the commits created during a rebase are unknown");
        }
        let count = count.ok();
        (count != Some(0)).then_some(Self { count, start, last })
    }

    /// Quelli creati dal terminale proprio mentre si abbandonava. Lo racconta la storia dei movimenti, se git la tiene.
    pub async fn created_meanwhile(turn: &ChangeTurn, suspended: &Suspended) -> Option<Self> {
        let since = suspended.status.head.commit()?;
        let start = suspended.start.clone()?;
        let movements = read_movements(turn.git().reader(), turn.layout(), since).await;
        let movements = movements.ok().flatten()?;
        let mut commits = movements.iter().rev();
        let last = commits.find(|movement| movement.reason.starts_with("commit"))?;
        Some(Self {
            count: None,
            start,
            last: last.to,
        })
    }

    /// Se non sono anche altrove, Annulla ci può tornare.
    pub async fn leave(self, turn: &ChangeTurn) -> u64 {
        let Self { count, start, last } = self;
        let unreachable = count_unreachable(turn.git().reader(), turn.layout(), last).await;
        if matches!(unreachable, Ok(0)) {
            return 0;
        }
        let label = UndoLabel::switched_to(&start);
        let back = Inverse::GoBack {
            from: start,
            to: Head::Detached { commit: last },
        };
        turn.journal().record(UndoStep::new(label, vec![back]));
        // Nel dubbio contano anche quelli copiati da git: l'avviso deve esserci.
        count.or(unreachable.ok()).unwrap_or(1)
    }
}
