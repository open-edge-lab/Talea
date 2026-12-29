//! Operazioni che portano la cartella di lavoro su un altro commit.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{ErrorCode, Head, OperationError, WorkTreeStatus};
use talea_git::{
    Arrival, GitError, HeadMover, Rewrite, can_follow_folders, find_overwritten,
    find_overwritten_by_first, read_head, read_status,
};

use super::ChangeTurn;
use super::attempt::{Plan, attempt, refuse_if_paused};
use super::hidden::refuse_hidden;
use super::in_the_way::{Ground, Needs, SetAside};
use super::local_work::ChangedFiles;
use super::merge_obstacles::MergeReach;
use super::movers::find_start;
use super::parking::{Parked, Reason, Restored};
use super::returning::pause_return;
use super::shape::Shape;
use crate::undo::{Inverse, UndoLabel, UndoStep};

/// Com'è andata un'operazione che riscrive dei file di lavoro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ChangeOutcome {
    Done {
        /// Vero se le modifiche locali, messe da parte, sono rimaste in uno stash perché vanno in
        /// conflitto.
        is_work_stashed: bool,
        /// Quanti commit si è lasciato indietro chi lavorava senza branch: nella storia non si vedono più.
        stray_commits: u64,
    },
    /// Non c'era nulla da fare: il branch contiene già tutto.
    Unchanged,
    /// Non è cambiato nulla: queste modifiche locali andrebbero perse.
    Blocked { files: Vec<String> },
    /// Alcuni file hanno due versioni fra cui scegliere.
    Conflicts,
    /// Si è fermata senza conflitti, per esempio su un commit da modificare.
    Paused,
    /// Un hook non ha permesso il commit, di solito spiegando perché.
    Refused { output: String },
}

impl ChangeOutcome {
    pub const DONE: Self = Self::done(false);

    pub const fn done(is_work_stashed: bool) -> Self {
        Self::Done {
            is_work_stashed,
            stray_commits: 0,
        }
    }

    /// Com'è andata tutta insieme un'operazione fatta di due spostamenti.
    pub fn followed_by(self, next: Self) -> Self {
        match (self, next) {
            (
                Self::Done {
                    is_work_stashed,
                    stray_commits,
                },
                Self::Done {
                    is_work_stashed: is_next_stashed,
                    stray_commits: next_stray,
                },
            ) => Self::Done {
                is_work_stashed: is_work_stashed || is_next_stashed,
                stray_commits: stray_commits + next_stray,
            },
            (_, next) => next,
        }
    }
}

/// Spostamento da eseguire.
#[derive(Debug, Clone)]
pub struct Relocation {
    pub label: UndoLabel,
    pub arrivals: Vec<Arrival>,
    pub aside: SetAside,
    /// Come si riconoscerà l'operazione, se si ferma.
    pub reason: Reason,
    /// Per un'unione, i file che cambierà.
    pub merge: Option<MergeReach>,
    /// Chi lo eseguirà.
    pub mover: HeadMover,
}

/// Esegue `work` e prepara il ritorno, che `back` ricava da dove si è arrivati e da dove si era. Ciò che
/// serve a `work` lo legge `prepare`, insieme alle altre letture.
///
/// Riesce, non cambia nulla, oppure si ferma sui conflitti.
pub async fn relocate<P>(
    turn: &ChangeTurn,
    relocation: Relocation,
    prepare: impl Future<Output = Result<P, GitError>>,
    work: impl AsyncFnOnce(P) -> Result<Rewrite, GitError>,
    back: impl AsyncFnOnce(Head, Head) -> Result<Vec<Inverse>, OperationError>,
) -> Result<ChangeOutcome, OperationError> {
    let Relocation {
        label,
        arrivals,
        aside,
        reason,
        merge,
        mover,
    } = relocation;
    let (git, layout) = (turn.git(), turn.layout());
    let refuse_hidden_ones = async {
        match &merge {
            Some(merge) => merge.refuse_hidden(turn).await,
            None => Ok(()),
        }
    };
    let (before, in_the_way, can_follow, hidden, prepared) = tokio::join!(
        read_status(git.reader(), layout),
        find_overwritten(git.reader(), layout, &arrivals),
        can_follow_folders(git.reader(), layout, &arrivals),
        Box::pin(refuse_hidden_ones),
        prepare,
    );
    let before = before?;
    refuse_if_paused(&before)?;
    // Se non si riesce a saperlo i file nuovi restano nella loro cartella, ed è la scelta più prudente.
    if matches!(can_follow, Ok(true)) {
        git.follow_folders();
    }
    let is_reversible = before.head.commit().is_some();
    let in_the_way = if is_reversible {
        in_the_way?
    } else {
        find_overwritten_by_first(git.reader(), layout, &arrivals).await?
    };
    refuse_ignored(&in_the_way, &before)?;
    hidden?;
    let prepared = prepared?;
    let found = Ground {
        before,
        parked: None,
        in_the_way,
    };
    let needs = Needs {
        arrivals: &arrivals,
        merge: merge.as_ref(),
    };
    let Ground {
        before,
        parked,
        in_the_way,
    } = found.cleared(turn, needs, aside, reason).await?;
    let outcome = if in_the_way.is_empty() {
        let plan = Plan {
            arrivals: &arrivals,
            rewritten: None,
            mover: &mover,
        };
        attempt(turn, &before, plan, work(prepared)).await
    } else {
        Ok(Rewrite::Blocked { files: in_the_way })
    };
    let (after, start) = match outcome {
        Ok(Rewrite::Done) => tokio::try_join!(read_head(git.reader(), layout), async {
            let shape = Shape::left_by(&mover, &arrivals);
            Ok(find_start(turn, &before.head, &mover, shape).await)
        },)?,
        Ok(Rewrite::Conflicts) => {
            if let Some(parked) = parked {
                parked.wait(turn);
            }
            return Ok(ChangeOutcome::Conflicts);
        }
        _ => (before.head.clone(), None),
    };
    if after == before.head {
        return stay(turn, outcome, parked, &before, aside).await;
    }
    let operation = match start {
        Some(start) => Some((label, back(after, start).await?)),
        None => None,
    };
    complete(turn, operation, parked).await
}

/// Il branch è rimasto dov'era: le modifiche messe da parte tornano, e si dice perché non è cambiato nulla.
async fn stay(
    turn: &ChangeTurn,
    outcome: Result<Rewrite, OperationError>,
    parked: Option<Parked>,
    before: &WorkTreeStatus,
    aside: SetAside,
) -> Result<ChangeOutcome, OperationError> {
    let was_put_aside = parked.is_some();
    if let Some(parked) = parked
        && let Err(error) = parked.give_back(turn).await
    {
        // Che siano rimaste nello stash conta più del motivo per cui l'operazione non è riuscita.
        tracing::warn!(?outcome, "the operation failed too");
        return Err(error);
    }
    match outcome? {
        Rewrite::Blocked { files } => {
            refuse_hidden(turn, &files).await?;
            if was_put_aside && aside == SetAside::Everything {
                return Err(still_in_the_way(&files));
            }
            Ok(ChangeOutcome::Blocked {
                files: or_every_change(files, before),
            })
        }
        Rewrite::Refused { output } => Ok(ChangeOutcome::Refused { output }),
        _ => Ok(ChangeOutcome::Unchanged),
    }
}

/// Come si chiama un'operazione, e che cosa fare per annullarla.
pub type Reversible = (UndoLabel, Vec<Inverse>);

/// Rimette a posto le modifiche messe da parte e rende annullabile l'operazione, se si può.
pub async fn complete(
    turn: &ChangeTurn,
    operation: Option<Reversible>,
    parked: Option<Parked>,
) -> Result<ChangeOutcome, OperationError> {
    let mut is_work_stashed = false;
    let mut work = Vec::new();
    if let Some(parked) = parked {
        match parked.restore(turn).await {
            Ok(Restored::Back { actions }) => work = actions,
            Ok(Restored::Stashed { actions }) => {
                work = actions;
                is_work_stashed = true;
            }
            Ok(Restored::ToChoose(returned)) => {
                pause_return(turn, operation, *returned).await?;
                return Ok(ChangeOutcome::Conflicts);
            }
            Err(error) => {
                // L'operazione è riuscita e si può annullare: le modifiche sono nello stash.
                tracing::error!(%error, "the local changes stay in a stash");
                is_work_stashed = true;
            }
        }
    }
    if let Some((label, mut actions)) = operation {
        actions.extend(work);
        record_step(turn, label, actions);
    }
    Ok(ChangeOutcome::done(is_work_stashed))
}

/// Rende annullabile un'operazione. I nomi per ultimi: se i file non tornano al loro posto, non si possono più
/// rimettere com'erano.
pub fn record_step(turn: &ChangeTurn, label: UndoLabel, mut actions: Vec<Inverse>) {
    actions.sort_by_key(Inverse::is_about_a_name);
    turn.journal().record(UndoStep::new(label, actions));
}

/// I file ignorati non si possono mettere da parte: di solito sono tanti, o segreti. Se sono d'intralcio
/// decide l'utente dove spostarli.
pub fn refuse_ignored(
    in_the_way: &[String],
    status: &WorkTreeStatus,
) -> Result<(), OperationError> {
    let known = ChangedFiles::of(status).all();
    let ignored = in_the_way.iter().filter(|name| !is_among(name, &known));
    let ignored: Vec<_> = ignored.cloned().collect();
    if ignored.is_empty() {
        Ok(())
    } else {
        Err(still_in_the_way(&ignored))
    }
}

/// Vero se `name` è fra i file indicati, o se al suo posto c'è una cartella che ne contiene.
fn is_among(name: &str, known: &BTreeSet<&str>) -> bool {
    let is_inside = |file: &&str, folder: &str| {
        let rest = file.strip_prefix(folder);
        rest.is_some_and(|rest| rest.starts_with('/'))
    };
    known.contains(name)
        || known.iter().any(|file| is_inside(file, name))
        || known.iter().any(|file| is_inside(&name, file))
}

/// Con delle modifiche in stage git può rifiutarsi senza dire quali file sono d'intralcio: in quel caso
/// lo sono tutti.
pub fn or_every_change(files: Vec<String>, status: &WorkTreeStatus) -> Vec<String> {
    if !files.is_empty() {
        return files;
    }
    let changes = status.staged.iter().chain(&status.unstaged);
    let names: BTreeSet<_> = changes.map(|file| &file.path).collect();
    names.into_iter().cloned().collect()
}

/// File d'intralcio che Talea non può mettere da parte.
pub fn still_in_the_way(files: &[String]) -> OperationError {
    let detail = format!("these files would be overwritten: {}", files.join(", "));
    OperationError::new(ErrorCode::FilesInTheWay, detail)
}
