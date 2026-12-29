//! Operazioni che portano la cartella di lavoro su un altro commit.

mod place;

use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{ErrorCode, Head, OperationError, WorkTreeStatus};
use talea_git::{
    Arrival, GitError, HeadMover, Rewrite, can_follow_folders, find_overwritten,
    find_overwritten_by_first, read_status,
};

use self::place::Place;
use super::ChangeTurn;
use super::attempt::{Plan, attempt, refuse_if_paused};
use super::hidden::refuse_hidden;
use super::in_the_way::{Ground, Needs, SetAside};
use super::merge_obstacles::MergeReach;
use super::obstacles::{or_every_change, refuse_ignored, still_in_the_way};
use super::parking::{Parked, Reason, Restored, Surroundings};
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
        /// File di cui la versione di prima è nel cestino: conteneva qualcosa che git non registra.
        kept_in_trash: Vec<String>,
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
    pub fn done(turn: &ChangeTurn, is_work_stashed: bool) -> Self {
        Self::Done {
            is_work_stashed,
            stray_commits: 0,
            kept_in_trash: turn.kept_in_trash().take(),
        }
    }
}

/// Spostamento da eseguire.
#[derive(Debug, Clone)]
pub struct Relocation {
    pub label: UndoLabel,
    pub arrivals: Vec<Arrival>,
    pub aside: SetAside,
    /// Branch per cui la si è decisa: se intanto l'utente è passato a un altro non parte. Manca se vale per qualsiasi.
    pub into: Option<String>,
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
        into,
        reason,
        merge,
        mover,
    } = relocation;
    let told_before = turn.kept_in_trash().names();
    let needs = Needs {
        arrivals: &arrivals,
        merge: merge.as_ref(),
    };
    let looking = look_before(turn, needs, into.as_deref(), prepare);
    let (found, prepared) = Box::pin(looking).await?;
    let branch = found.before.head.branch().map(str::to_owned);
    let Ground {
        before,
        parked,
        in_the_way,
    } = found.cleared(turn, needs, aside, reason).await?;
    // Mettere da parte le modifiche dura, e senza di loro dal terminale si passa più facilmente a un altro branch.
    let outcome = if before.head.branch() != branch.as_deref() {
        Err(elsewhere())
    } else if in_the_way.is_empty() {
        let plan = Plan {
            arrivals: &arrivals,
            rewritten: None,
            mover: &mover,
        };
        // In un'allocazione a sé: è grande.
        Box::pin(attempt(turn, &before, plan, work(prepared))).await
    } else {
        Ok(Rewrite::Blocked { files: in_the_way })
    };
    let (place, surroundings) = match outcome {
        Ok(Rewrite::Done) => {
            let shape = Shape::left_by(&mover, &arrivals);
            // Quasi sempre le modifiche messe da parte tornano subito: intanto si guarda che cosa c'è.
            let looking = async {
                match &parked {
                    Some(parked) => Some(parked.look_around(turn).await),
                    None => None,
                }
            };
            let (place, looked) =
                tokio::join!(Place::reached(turn, &before.head, &mover, shape), looking);
            (place?, looked)
        }
        Ok(Rewrite::Conflicts) => {
            if let Some(parked) = parked {
                parked.wait(turn).await;
            }
            return Ok(ChangeOutcome::Conflicts);
        }
        _ => (Place::same(&before.head), None),
    };
    if place.head == before.head {
        let outcome = stay(turn, outcome, parked, &before, aside).await;
        if !is_work_left_aside(&outcome) {
            // Nessun file è stato sostituito: le copie restano nel cestino, ma non c'è nulla da dire.
            turn.kept_in_trash().keep_only(&told_before);
        }
        return outcome;
    }
    let operation = match place.start {
        Some(start) => Some((label, back(place.head, start).await?)),
        None => None,
    };
    complete(turn, operation, parked.zip(surroundings)).await
}

/// Guarda se si può cominciare, e che cosa c'è d'intralcio. Finché non si tocca nulla si legge tutto insieme.
async fn look_before<P>(
    turn: &ChangeTurn,
    needs: Needs<'_>,
    into: Option<&str>,
    prepare: impl Future<Output = Result<P, GitError>>,
) -> Result<(Ground, P), OperationError> {
    let Needs { arrivals, merge } = needs;
    let (git, layout) = (turn.git(), turn.layout());
    let refuse_hidden_ones = async {
        match merge {
            Some(merge) => merge.refuse_hidden(turn).await,
            None => Ok(()),
        }
    };
    let (before, in_the_way, can_follow, hidden, prepared) = tokio::join!(
        read_status(git.reader(), layout),
        find_overwritten(git.reader(), layout, arrivals),
        can_follow_folders(git.reader(), layout, arrivals),
        Box::pin(refuse_hidden_ones),
        prepare,
    );
    let before = before?;
    refuse_if_paused(&before)?;
    if into.is_some_and(|into| before.head.branch() != Some(into)) {
        return Err(elsewhere());
    }
    // Se non si riesce a saperlo i file nuovi restano nella loro cartella, ed è la scelta più prudente.
    if matches!(can_follow, Ok(true)) {
        git.follow_folders();
    }
    let is_reversible = before.head.commit().is_some();
    let in_the_way = if is_reversible {
        in_the_way?
    } else {
        find_overwritten_by_first(git.reader(), layout, arrivals).await?
    };
    refuse_ignored(&in_the_way, &before)?;
    hidden?;
    let found = Ground {
        before,
        parked: None,
        in_the_way,
    };
    Ok((found, prepared?))
}

fn elsewhere() -> OperationError {
    let detail = "another branch was chosen in the meantime";
    OperationError::new(ErrorCode::FilesChanged, detail)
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

fn is_work_left_aside<T>(outcome: &Result<T, OperationError>) -> bool {
    let error = outcome.as_ref().err();
    error.is_some_and(|error| error.code == ErrorCode::LocalChangesStashed)
}

/// Come si chiama un'operazione, e che cosa fare per annullarla.
pub type Reversible = (UndoLabel, Vec<Inverse>);

/// Modifiche che stanno per tornare, e che cosa troveranno.
pub type Returning = (Parked, Result<Surroundings, OperationError>);

/// Rimette a posto le modifiche messe da parte e rende annullabile l'operazione, se si può.
pub async fn complete(
    turn: &ChangeTurn,
    operation: Option<Reversible>,
    returning: Option<Returning>,
) -> Result<ChangeOutcome, OperationError> {
    let mut is_work_stashed = false;
    let mut work = Vec::new();
    if let Some((parked, surroundings)) = returning {
        match parked.restore(turn, surroundings).await {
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
    Ok(ChangeOutcome::done(turn, is_work_stashed))
}

/// Rende annullabile un'operazione. I nomi per ultimi: se i file non tornano al loro posto, non si possono più
/// rimettere com'erano.
pub fn record_step(turn: &ChangeTurn, label: UndoLabel, mut actions: Vec<Inverse>) {
    actions.sort_by_key(Inverse::is_about_a_name);
    turn.journal().record(UndoStep::new(label, actions));
}
