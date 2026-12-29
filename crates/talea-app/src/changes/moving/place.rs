//! Dove si è arrivati, e da dove.

use talea_core::Head;
use talea_git::{GitError, HeadMover, read_head};

use crate::changes::ChangeTurn;
use crate::changes::movers::find_start;
use crate::changes::shape::Shape;

/// Dove si trova la testa dopo un'operazione.
pub(super) struct Place {
    pub head: Head,
    /// Da dove è partita. Manca se non ci si può tornare.
    pub start: Option<Head>,
}

impl Place {
    pub fn same(head: &Head) -> Self {
        Self {
            head: head.clone(),
            start: None,
        }
    }

    pub async fn reached(
        turn: &ChangeTurn,
        before: &Head,
        mover: &HeadMover,
        shape: Option<Shape>,
    ) -> Result<Self, GitError> {
        // In quest'ordine: un commit creato intanto da qualcun altro si trova fra gli spostamenti, e allora non si può
        // tornare indietro. Letto per ultimo sembrerebbe dell'operazione, e resterebbe senza branch.
        Ok(Self {
            head: read_head(turn.git().reader(), turn.layout()).await?,
            start: find_start(turn, before, mover, shape).await,
        })
    }
}
