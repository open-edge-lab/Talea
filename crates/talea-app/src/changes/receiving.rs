//! Unire al branch corrente ciò che si è appena scaricato.

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{AnyBranch, CommitId, CommitSummary, ErrorCode, Head, OperationError, PullWay};
use talea_git::{
    Followed, MergeSource, NamedReference, PullSettings, Received, Replaying, Rewritten,
    has_conflicts, read_head, read_paused, read_pull_settings, read_received,
};

use super::ChangeTurn;
use super::attempt::still_paused;
use super::in_the_way::SetAside;
use super::merging::{Incoming, MergeStart, advance_to, merge_commit};
use super::moving::ChangeOutcome;
use super::obstacles::still_in_the_way;
use super::replaying::replay_onto;
use crate::undo::UndoLabel;

/// Com'è andato un pull. Ciò che è stato scaricato resta comunque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum PullOutcome {
    /// Nel remoto non c'era nulla di nuovo.
    UpToDate,
    Done {
        /// Branch remoto, come `origin/main`.
        from: String,
        /// Commit arrivati.
        received: u64,
        /// Commit tolti, perché nel remoto non ci sono più.
        withdrawn: usize,
        /// Vero se le modifiche locali, messe da parte, sono rimaste in uno stash.
        is_work_stashed: bool,
        /// File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
        kept_in_trash: Vec<String>,
    },
    /// Alcuni file hanno due versioni fra cui scegliere: fra i commit, o fra quelli e le modifiche locali.
    Conflicts,
    /// Il rebase si è fermato senza conflitti.
    Paused,
    /// Un hook non ha permesso il commit di unione.
    Refused { output: String },
    /// Non si è unito nulla: qualcuno ha riscritto il branch remoto, e unendo tornerebbero dei commit che ha tolto.
    Rewritten {
        from: AnyBranch,
        withdrawn: Vec<CommitSummary>,
        /// L'ultimo di loro: chi va avanti senza deve dire che li ha visti.
        last: CommitId,
        /// Commit dell'utente, venuti dopo.
        own: u64,
    },
    /// Non si è unito nulla: mentre si scaricava l'utente è passato a un altro branch.
    BranchChanged,
}

/// Dove si trova il branch da cui si riceve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundAt {
    /// È di questo stesso repository.
    Here,
    /// Manca il commit se nel remoto non c'è, e non se ne conosce nessuno.
    Remote {
        url: String,
        commit: Option<CommitId>,
    },
}

/// Che cosa ha chiesto l'utente.
#[derive(Debug, Clone, Copy, Default)]
pub struct WantedPull {
    /// Se manca vale la sua configurazione.
    pub way: Option<PullWay>,
    /// L'ultimo dei commit che ha visto non esserci più nel remoto, e che non vuole tenere.
    pub withdrawn: Option<CommitId>,
}

/// Unisce al branch indicato, se è ancora quello corrente, ciò che si è appena scaricato. Dalla cartella toglie solo le
/// modifiche d'intralcio, e poi le rimette.
pub async fn receive(
    turn: &ChangeTurn,
    branch: &str,
    followed: &Followed,
    found: FoundAt,
    wanted: WantedPull,
) -> Result<PullOutcome, OperationError> {
    let (git, layout) = (turn.git().reader(), turn.layout());
    let tracking = followed.tracking.full_name();
    // Lo stato di tutti i file si legge più avanti, un attimo prima di toccarne qualcuno.
    let (head, paused, has_conflicts, known, mut settings) = tokio::try_join!(
        read_head(git, layout),
        read_paused(git, layout),
        has_conflicts(git, layout),
        NamedReference::read(git, layout, tracking.clone()),
        read_pull_settings(git, layout, branch),
    )?;
    if paused.is_some() || has_conflicts {
        return Err(still_paused());
    }
    let is_unborn = match &head {
        Head::Branch { name, .. } if name == branch => false,
        Head::Unborn { name } if name == branch => true,
        _ => return Ok(PullOutcome::BranchChanged),
    };
    let (source, commit) = match found {
        FoundAt::Remote { url, commit } => {
            let name = followed.name().to_owned();
            (MergeSource::Pulled { name, url }, commit)
        }
        FoundAt::Here => {
            let source = MergeSource::Branch(followed.tracking.clone());
            (source, known.commit())
        }
    };
    let commit = commit.ok_or_else(|| {
        let detail = format!("{tracking} does not exist");
        OperationError::new(ErrorCode::RemoteBranchMissing, detail)
    })?;
    let pulling = Pulling {
        turn,
        withdrawn: wanted.withdrawn,
        into: branch,
        commit,
        from: &followed.tracking,
        source,
    };
    if is_unborn {
        let outcome = pulling
            .attempt(&Joining::Advance, SetAside::Nothing)
            .await?;
        return pulling.described(outcome, 0, 0);
    }
    let received = read_received(git, layout, &tracking, commit).await?;
    settings.way = wanted.way.unwrap_or(settings.way);
    // In un'allocazione a sé: è grande.
    Box::pin(pulling.join(head, received, settings)).await
}

/// Come unire ciò che è arrivato.
#[derive(Debug)]
enum Joining {
    /// Il branch corrente non ha altro, e basta spostarlo.
    Advance,
    Merge(MergeStart),
    Replay(Replaying),
}

struct Pulling<'a> {
    turn: &'a ChangeTurn,
    withdrawn: Option<CommitId>,
    /// Branch che riceve.
    into: &'a str,
    commit: CommitId,
    from: &'a AnyBranch,
    source: MergeSource,
}

impl Pulling<'_> {
    async fn join(
        self,
        head: Head,
        received: Received,
        settings: PullSettings,
    ) -> Result<PullOutcome, OperationError> {
        let PullSettings {
            way,
            keeps_merges,
            always_merges,
        } = settings;
        if let Some(rewritten) = received.rewritten {
            let Rewritten {
                last,
                own,
                withdrawn,
            } = rewritten;
            if way != PullWay::Rebase || !self.knows_withdrawn(last) {
                return Ok(PullOutcome::Rewritten {
                    from: self.from.clone(),
                    withdrawn,
                    last,
                    own,
                });
            }
            let replaying = Replaying {
                after: Some(last),
                keeps_merges,
            };
            let outcome = self.start(Joining::Replay(replaying)).await?;
            return self.described(outcome, received.new, withdrawn.len());
        }
        if received.new == 0 {
            return Ok(PullOutcome::UpToDate);
        }
        let can_advance = received.own == 0;
        let joining = match way {
            PullWay::Merge if can_advance && !always_merges => Joining::Advance,
            PullWay::Merge => Joining::Merge(MergeStart {
                head,
                bases: received.bases,
            }),
            _ if can_advance => Joining::Advance,
            PullWay::Rebase => Joining::Replay(Replaying {
                after: None,
                keeps_merges,
            }),
            PullWay::FastForward => {
                let detail = "the current branch has commits that the remote does not";
                return Err(OperationError::new(ErrorCode::CannotFastForward, detail));
            }
        };
        let outcome = self.start(joining).await?;
        self.described(outcome, received.new, 0)
    }

    /// Vero se quei commit nel remoto c'erano davvero, o se l'utente li ha appena visti. Quelli che git ricorda
    /// soltanto possono essere suoi: un altro branch, che per il disco è lo stesso, può essere passato di lì.
    fn knows_withdrawn(&self, last: CommitId) -> bool {
        let names = self.turn.repository().network().remote_names();
        self.withdrawn == Some(last) || names.has_seen(self.turn.layout(), self.from, last)
    }

    /// Mette da parte solo le modifiche d'intralcio. Se git si ferma davanti a una che non lo sembrava, tutte.
    async fn start(&self, mut joining: Joining) -> Result<ChangeOutcome, OperationError> {
        let outcome = self.attempt(&joining, SetAside::InTheWay).await?;
        if !matches!(outcome, ChangeOutcome::Blocked { .. }) {
            return Ok(outcome);
        }
        tracing::info!(?outcome, "putting every local change aside");
        if let Joining::Merge(start) = &mut joining {
            // Intanto può esserci un altro commit.
            *start = MergeStart::read(self.turn, self.commit).await?;
        }
        self.attempt(&joining, SetAside::Everything).await
    }

    async fn attempt(
        &self,
        joining: &Joining,
        aside: SetAside,
    ) -> Result<ChangeOutcome, OperationError> {
        let incoming = Incoming {
            commit: self.commit,
            branch: self.from.clone(),
            label: UndoLabel::Pulled {
                from: self.from.to_string(),
            },
            aside,
            lets_choose: true,
            into: Some(self.into.to_owned()),
        };
        match joining {
            Joining::Advance => advance_to(self.turn, &incoming).await,
            Joining::Merge(start) => {
                merge_commit(self.turn, incoming, self.source.clone(), start).await
            }
            Joining::Replay(replaying) => replay_onto(self.turn, incoming, *replaying).await,
        }
    }

    fn described(
        &self,
        outcome: ChangeOutcome,
        received: u64,
        withdrawn: usize,
    ) -> Result<PullOutcome, OperationError> {
        Ok(match outcome {
            ChangeOutcome::Done {
                is_work_stashed,
                kept_in_trash,
                ..
            } => PullOutcome::Done {
                from: self.from.to_string(),
                received,
                withdrawn,
                is_work_stashed,
                kept_in_trash,
            },
            ChangeOutcome::Unchanged => PullOutcome::UpToDate,
            ChangeOutcome::Conflicts => PullOutcome::Conflicts,
            ChangeOutcome::Paused => PullOutcome::Paused,
            ChangeOutcome::Refused { output } => PullOutcome::Refused { output },
            ChangeOutcome::Blocked { files } => return Err(still_in_the_way(&files)),
        })
    }
}
