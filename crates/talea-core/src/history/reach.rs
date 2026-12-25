//! Quali commit si raggiungono seguendo i genitori.

use schemars::JsonSchema;
use serde::Serialize;

use super::commit_store::{CommitStore, Position};

/// Insieme di commit di un archivio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionSet(Vec<bool>);

impl PositionSet {
    pub fn empty(store: &CommitStore) -> Self {
        Self(vec![false; store.len()])
    }

    /// Aggiunge un commit e dice se prima mancava.
    pub fn insert(&mut self, position: Position) -> bool {
        !std::mem::replace(&mut self.0[position.0], true)
    }

    pub fn contains(&self, position: Position) -> bool {
        // Un commit arrivato dopo la creazione dell'insieme non può farne parte.
        self.0.get(position.0).copied().unwrap_or(false)
    }
}

/// Commit di partenza e tutti i loro antenati.
pub fn reachable(store: &CommitStore, starts: impl IntoIterator<Item = Position>) -> PositionSet {
    let mut found = PositionSet::empty(store);
    let mut pending: Vec<_> = starts.into_iter().collect();
    while let Some(position) = pending.pop() {
        if found.insert(position) {
            pending.extend(store.parents(position));
        }
    }
    found
}

/// Quanto un branch si è allontanato da quello che segue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Distance {
    /// Commit presenti solo nel branch.
    pub ahead: usize,
    /// Commit presenti solo in quello seguito.
    pub behind: usize,
}

pub fn distance(store: &CommitStore, branch: Position, upstream: Position) -> Distance {
    if branch == upstream {
        return Distance {
            ahead: 0,
            behind: 0,
        };
    }
    let mine = reachable(store, [branch]);
    let theirs = reachable(store, [upstream]);
    let only_in = |first: &PositionSet, second: &PositionSet| {
        let pairs = first.0.iter().zip(&second.0);
        pairs.filter(|(first, second)| **first && !**second).count()
    };
    Distance {
        ahead: only_in(&mine, &theirs),
        behind: only_in(&theirs, &mine),
    }
}
