//! Ordine in cui mostrare i commit.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::commit_store::{CommitStore, Position};
use super::reach::{PositionSet, reachable};

/// Commit raggiungibili da `starts`, dal più recente al più vecchio.
///
/// Un genitore sta sempre sotto tutti i suoi figli, anche quando le date dicono il contrario
/// perché l'orologio di qualcuno era sbagliato. A parità di data vale l'ordine di `starts` e poi
/// quello di arrivo, che è quello già mostrato durante la lettura.
///
/// Con gli innesti (`info/grafts`, `refs/replace`) un commit può risultare antenato di sé stesso:
/// allora un figlio finisce sotto il genitore, ma nessuno manca.
pub fn newest_first(
    store: &CommitStore,
    starts: impl IntoIterator<Item = Position>,
) -> Vec<Position> {
    let starts: Vec<_> = starts.into_iter().collect();
    let included = reachable(store, starts.iter().copied());
    let mut waiting_children = count_children(store, &included);
    let mut ready: BinaryHeap<_> = starts
        .iter()
        .filter(|start| waiting_children[start.0] == 0)
        .map(|start| candidate(store, *start))
        .collect();
    let mut ordered = Vec::new();
    let mut placed = PositionSet::empty(store);
    let mut left_out = None;
    loop {
        let next = ready.pop().or_else(|| {
            let find = || not_placed(store, &included, &placed);
            left_out.get_or_insert_with(find).pop()
        });
        let Some((_, Reverse(position))) = next else {
            return ordered;
        };
        if !placed.insert(position) {
            continue;
        }
        ordered.push(position);
        for parent in store.parents(position) {
            waiting_children[parent.0] -= 1;
            if waiting_children[parent.0] == 0 {
                ready.push(candidate(store, parent));
            }
        }
    }
}

/// Commit che aspettano ancora un figlio quando non ce ne sono più di pronti: fanno parte di un ciclo
/// o ne discendono.
fn not_placed(
    store: &CommitStore,
    included: &PositionSet,
    placed: &PositionSet,
) -> BinaryHeap<Candidate> {
    (0..store.len())
        .map(Position)
        .filter(|position| included.contains(*position) && !placed.contains(*position))
        .map(|position| candidate(store, position))
        .collect()
}

type Candidate = (i64, Reverse<Position>);

fn candidate(store: &CommitStore, position: Position) -> Candidate {
    let committed_at = store
        .get(position)
        .map_or(i64::MIN, |commit| commit.committed_at);
    (committed_at, Reverse(position))
}

/// Figli di ogni commit fra quelli inclusi. Lo stesso genitore nominato due volte conta due volte,
/// come nel ciclo che li toglie.
fn count_children(store: &CommitStore, included: &PositionSet) -> Vec<usize> {
    let mut children = vec![0; store.len()];
    let positions = (0..store.len()).map(Position);
    for position in positions.filter(|position| included.contains(*position)) {
        for parent in store.parents(position) {
            children[parent.0] += 1;
        }
    }
    children
}
