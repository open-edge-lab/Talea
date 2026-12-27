//! Modifiche locali che impediscono un'operazione.

use talea_core::{OperationError, RepositoryLayout, WorkTreeStatus};
use talea_git::{Arrival, find_overwritten, read_status};

use super::ChangeTurn;
use super::merge_obstacles::MergeReach;
use super::parking::{Parked, Reason};

/// La cartella un attimo prima di cominciare.
pub struct Ground {
    pub before: WorkTreeStatus,
    pub parked: Option<Parked>,
    /// File per cui non si può cominciare.
    pub in_the_way: Vec<String>,
}

impl Ground {
    /// Mette da parte tutte le modifiche, e guarda di nuovo.
    pub async fn cleared(
        self,
        turn: &ChangeTurn,
        arrivals: &[Arrival],
        reason: Reason,
    ) -> Result<Self, OperationError> {
        let parked = Parked::put_everything_aside(turn, &self.before, reason).await?;
        let Some(parked) = parked else {
            return Ok(self);
        };
        let (git, layout) = (turn.git().reader(), turn.layout());
        let looked = tokio::try_join!(
            read_status(git, layout),
            // Ciò che è ignorato non si mette da parte, e può trovarsi accanto a ciò che lo è stato.
            find_overwritten(git, layout, arrivals),
        );
        match looked {
            Ok((before, in_the_way)) => Ok(Self {
                before,
                parked: Some(parked),
                in_the_way,
            }),
            Err(error) => {
                parked.give_back(turn).await?;
                Err(error.into())
            }
        }
    }

    /// Un'unione vuole anche lo stage pulito, e senza modifiche i file che cambierà.
    pub fn with_obstacles_to(
        mut self,
        layout: &RepositoryLayout,
        merge: Option<&MergeReach>,
    ) -> Self {
        if let Some(merge) = merge {
            self.in_the_way
                .extend(merge.obstacles(layout, &self.before));
            self.in_the_way.sort();
            self.in_the_way.dedup();
        }
        self
    }
}
