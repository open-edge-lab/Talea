//! Che cosa ha fatto un comando, visto dai commit che ha lasciato. Serve quando git non ricorda chi ha spostato la
//! testa: l'utente gli ha chiesto di non farlo (`core.logAllRefUpdates`), o quella memoria è scaduta.

use talea_core::{CommitId, Head, PausedOperation};
use talea_git::{
    Arrival, GitError, HeadMover, Replayed, count_own_commits, read_commit, read_head,
};

use super::ChangeTurn;

/// Come devono essere i commit se ha lavorato solo il comando. Se nel frattempo ne ha creato uno qualcun altro sono
/// diversi, e tornando indietro il suo resterebbe senza branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Un'unione fra il punto di partenza e un altro commit.
    Merge,
    /// Un commit solo sopra al punto di partenza.
    OneMore,
    /// Copie dei commit di partenza, sopra a un altro.
    Replayed { onto: CommitId },
    /// Proprio questo commit, che c'era già.
    At(CommitId),
    /// Un altro branch, dove ciò che si aggiunge resta. O, senza branch, proprio questo commit.
    Switched { to: Option<CommitId> },
}

impl Shape {
    /// Niente se dai commit non si può dire.
    pub fn left_by(command: &HeadMover, arrivals: &[Arrival]) -> Option<Self> {
        let mut whole = arrivals.iter().filter_map(|arrival| match arrival {
            Arrival::Whole { commit } => CommitId::parse(commit),
            _ => None,
        });
        let whole = whole.next();
        match command {
            HeadMover::Merge(_) => Some(whole.map_or(Self::Merge, Self::At)),
            HeadMover::CherryPick | HeadMover::Revert => Some(Self::OneMore),
            HeadMover::Rebase => whole.map(|onto| Self::Replayed { onto }),
            HeadMover::Reset => whole.map(Self::At),
            HeadMover::Switch => Some(Self::Switched { to: whole }),
        }
    }

    /// Ciò che lascia un'operazione in pausa, quando finisce. Di un commit solo non si può dire: subito dopo averlo
    /// creato l'utente può averlo corretto (`--amend`), e avrebbe gli stessi genitori.
    pub fn left_by_paused(paused: &PausedOperation) -> Option<Self> {
        match paused {
            PausedOperation::Rebase { onto, .. } => Some(Self::Replayed { onto: *onto }),
            PausedOperation::Merge { .. }
            | PausedOperation::CherryPick { .. }
            | PausedOperation::Revert { .. }
            | PausedOperation::ApplyPatches { .. }
            | PausedOperation::WorkReturn { .. } => None,
        }
    }

    /// Vero se la testa, partita da `start`, si trova proprio dove l'avrebbe portata il comando. Nel dubbio è falso.
    pub async fn is_found(self, turn: &ChangeTurn, start: CommitId) -> bool {
        self.look(turn, start).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "the commits left by a command are unknown");
            false
        })
    }

    async fn look(self, turn: &ChangeTurn, start: CommitId) -> Result<bool, GitError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        let now = read_head(git, layout).await?;
        let Some(head) = now.commit() else {
            return Ok(false);
        };
        let parents = async || Ok::<_, GitError>(read_commit(git, layout, head).await?.parents);
        Ok(match self {
            Self::At(commit) => head == commit,
            Self::Switched { to } => matches!(now, Head::Branch { .. }) || to == Some(head),
            Self::OneMore => parents().await? == [start],
            Self::Merge => matches!(parents().await?.as_slice(), [first, _] if *first == start),
            Self::Replayed { onto } => {
                let replayed = Replayed { start, onto, head };
                count_own_commits(git, layout, replayed).await? == 0
            }
        })
    }
}
