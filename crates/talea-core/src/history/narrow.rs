//! Storia ridotta ai soli commit che interessano.

use super::commit_store::{CommitStore, Position};
use super::lanes::Link;

/// Tiene i commit scelti, collegando ciascuno all'antenato più vicino rimasto.
///
/// `ordered` va dal più recente al più vecchio. Un collegamento che salta dei commit è indiretto e
/// nel grafo appare tratteggiato.
pub fn keep_only(
    store: &CommitStore,
    ordered: &[Position],
    is_kept: impl Fn(Position) -> bool,
) -> Vec<(Position, Option<Link>)> {
    // Dal più vecchio, così l'antenato di ogni genitore è già noto.
    let mut nearest: Vec<Option<Position>> = vec![None; store.len()];
    let mut kept = Vec::new();
    for position in ordered.iter().rev().copied() {
        let ancestor = store.parents(position).find_map(|parent| nearest[parent.0]);
        if is_kept(position) {
            let link = ancestor.map(|target| Link {
                target,
                is_direct: store.parents(position).any(|parent| parent == target),
            });
            kept.push((position, link));
            nearest[position.0] = Some(position);
        } else {
            nearest[position.0] = ancestor;
        }
    }
    kept.reverse();
    kept
}
