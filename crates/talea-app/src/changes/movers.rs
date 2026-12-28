//! Chi ha mosso la testa mentre lavorava un comando di Talea: lui, o qualcun altro.
//!
//! Finché un hook lavora, dal terminale si può creare un commit. Tornando indietro non deve sparire: git la sua storia
//! la ricorda, spostamento per spostamento.

use talea_core::{CommitId, Head, PausedOperation};
use talea_git::{Arrival, HeadMover, Movement, read_movements};

use super::ChangeTurn;
use super::shape::Shape;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Movers {
    /// Il comando, partendo da qui. Può non essere dove si pensava: qualcuno ha fatto in tempo a creare un commit
    /// prima.
    Command { start: Head },
    /// Solo qualcun altro.
    Others,
    /// Il comando, e anche qualcun altro in un modo che non si può separare.
    Mixed,
    /// Git non se ne ricorda: glielo ha chiesto l'utente (`core.logAllRefUpdates`), o la sua memoria è stata svuotata.
    Unknown,
}

/// Da dove è partito un comando riuscito, per poterci tornare. Niente se non c'erano commit, o se tornandoci si
/// lascerebbero indietro quelli creati da qualcun altro mentre lavorava. `shape` è ciò che lascia quando lavora da
/// solo.
pub async fn find_start(
    turn: &ChangeTurn,
    before: &Head,
    command: &HeadMover,
    shape: Option<Shape>,
) -> Option<Head> {
    let known = before.commit()?;
    match read_movers(turn, before, known, command).await {
        Movers::Command { start } => Some(start),
        Movers::Unknown if shape?.is_found(turn, known).await => Some(before.clone()),
        Movers::Unknown | Movers::Others | Movers::Mixed => None,
    }
}

/// Vero se un'operazione che si era fermata è arrivata in fondo da sola, partendo da `start`. Annullandola, un commit
/// creato da qualcun altro durante la pausa, o subito dopo, resterebbe senza branch.
pub async fn has_gone_alone(turn: &ChangeTurn, paused: &PausedOperation, start: &Head) -> bool {
    let Some(known) = start.commit() else {
        return true;
    };
    let movements = read_movements(turn.git().reader(), turn.layout(), known).await;
    let Some(movements) = movements.ok().flatten() else {
        return match Shape::left_by_paused(paused) {
            Some(shape) => shape.is_found(turn, known).await,
            None => false,
        };
    };
    // Dopo la fine di un rebase un hook può creare un commit, e raccontarlo con il nome dell'operazione.
    let end = movements
        .iter()
        .position(|it| HeadMover::Rebase.is_done_with(it));
    let is_last = end.is_none_or(|end| end + 1 == movements.len());
    movements.len() <= 1 || is_last && movements.iter().all(|it| it.is_step_of(paused))
}

/// Vero se il ritorno del branch a un commit è l'ultima cosa successa, e niente è rimasto fuori.
pub async fn has_just_reset(turn: &ChangeTurn, before: &Head, target: CommitId) -> bool {
    let shape = Some(Shape::At(target));
    let start = find_start(turn, before, &HeadMover::Reset, shape).await;
    start.as_ref() == Some(before)
}

/// Vero se riportando altrove il branch ne è rimasto fuori un commit che qualcun altro aveva appena creato.
pub async fn has_left_commits_behind(
    turn: &ChangeTurn,
    before: &Head,
    command: &HeadMover,
) -> bool {
    if *command != HeadMover::Reset {
        return false;
    }
    // Senza quella memoria non lo si viene a sapere.
    let start = find_start(turn, before, command, None).await;
    start.is_some_and(|start| start != *before)
}

/// Dove deve trovarsi la testa dopo un comando che non è riuscito. Niente se non si può rimediare senza rischiare il
/// lavoro di qualcun altro.
pub async fn find_home(
    turn: &ChangeTurn,
    before: &Head,
    failed: &Head,
    command: &HeadMover,
    arrivals: &[Arrival],
) -> Option<Head> {
    let Some(known) = before.commit().filter(|_| failed != before) else {
        return Some(before.clone());
    };
    let reached = failed.commit().map(|commit| commit.to_string());
    let is_arrived = || arrivals.iter().any(|arrival| arrival.commit() == reached);
    match read_movers(turn, before, known, command).await {
        Movers::Command { start } => Some(start),
        // Il commit di qualcun altro non si tocca: si tolgono solo i file portati dal comando.
        Movers::Others => Some(failed.clone()),
        // Si trova proprio dove il comando la doveva portare: non c'è altro da perdere.
        Movers::Unknown if reached.is_some() && is_arrived() => Some(before.clone()),
        Movers::Mixed | Movers::Unknown => None,
    }
}

/// `known` è il commit di `before`.
async fn read_movers(
    turn: &ChangeTurn,
    before: &Head,
    known: CommitId,
    command: &HeadMover,
) -> Movers {
    match read_movements(turn.git().reader(), turn.layout(), known).await {
        Ok(Some(movements)) => tell_apart(&movements, before, known, command),
        Ok(None) => Movers::Unknown,
        Err(error) => {
            tracing::warn!(%error, "git does not tell who moved the head");
            Movers::Unknown
        }
    }
}

fn tell_apart(
    movements: &[Movement],
    before: &Head,
    known: CommitId,
    command: &HeadMover,
) -> Movers {
    let is_own = |movement: &&Movement| command.has_made(movement);
    let earlier = movements.iter().take_while(|movement| !is_own(movement));
    let (earlier, own) = movements.split_at(earlier.count());
    if own.is_empty() && !earlier.is_empty() {
        return Movers::Others;
    }
    // Passando a un altro branch, qualcuno ha cambiato anche ciò che il comando avrebbe mosso.
    let has_switched = earlier.iter().any(|it| HeadMover::Switch.has_made(it));
    let last = own.iter().position(|it| command.is_done_with(it));
    let has_followers = last.is_some_and(|last| last + 1 < own.len());
    if has_switched || has_followers || !own.iter().all(|it| command.has_made(it)) {
        return Movers::Mixed;
    }
    let commit = earlier.last().map_or(known, |movement| movement.to);
    let start = match before {
        Head::Branch { name, .. } | Head::Unborn { name } => Head::Branch {
            name: name.clone(),
            commit,
        },
        Head::Detached { .. } => Head::Detached { commit },
    };
    Movers::Command { start }
}

#[cfg(test)]
mod tests {
    use talea_core::{AnyBranch, CommitId, Head, ReferenceName};
    use talea_git::{HeadMover, Movement};

    use super::{Movers, tell_apart};

    fn on_main(digit: &str) -> Head {
        Head::Branch {
            name: "main".to_owned(),
            commit: commit(digit),
        }
    }

    fn commit(digit: &str) -> CommitId {
        CommitId::parse(&digit.repeat(40)).unwrap()
    }

    #[test]
    fn commits_of_others_are_told_apart() {
        let name = ReferenceName::parse("topic").unwrap();
        let merge = HeadMover::Merge(AnyBranch::Local { name });
        let from = |digit| Movers::Command {
            start: on_main(digit),
        };
        let cases: &[(&HeadMover, &[&str], Movers)] = &[
            (&merge, &[], from("0")),
            (
                &merge,
                &["merge topic: Merge made by the 'talea' strategy."],
                from("0"),
            ),
            (
                &merge,
                &["commit: Fix", "merge topic: Fast-forward"],
                from("1"),
            ),
            (&merge, &["commit: Fix"], Movers::Others),
            (&merge, &["merge topics: Fast-forward"], Movers::Others),
            (
                &merge,
                &["merge topic: Fast-forward", "commit: Fix"],
                Movers::Mixed,
            ),
            // Un commit creato da un hook.
            (
                &merge,
                &["merge topic: Fast-forward", "merge topic: Hook"],
                Movers::Mixed,
            ),
            (
                &merge,
                &["checkout: moving from a to b", "merge topic: x"],
                Movers::Mixed,
            ),
            (
                &HeadMover::Rebase,
                &["rebase (start): checkout topic", "rebase (pick): One"],
                from("0"),
            ),
            (
                &HeadMover::Rebase,
                &["rebase (finish): returning to x", "rebase: x"],
                Movers::Mixed,
            ),
            (
                &HeadMover::Switch,
                &["branch: Reset to x", "checkout: moving from a to b"],
                from("0"),
            ),
        ];
        for (command, reasons, expected) in cases {
            let movements = reasons.iter().enumerate().map(|(index, reason)| Movement {
                to: commit(&(index + 1).to_string()),
                reason: (*reason).to_owned(),
            });
            let movements: Vec<_> = movements.collect();
            let found = tell_apart(&movements, &on_main("0"), commit("0"), command);
            assert_eq!(found, *expected, "{reasons:?}");
        }
    }
}
