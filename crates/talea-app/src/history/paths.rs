//! Percorsi cercati nella storia: quali commit li cambiano.

use std::collections::VecDeque;

use talea_core::history::PositionSet;

/// Percorsi di cui si conserva la risposta: quello in uso e gli ultimi prima di lui.
const KEPT_PATHS: usize = 4;

/// Risposte valide per i riferimenti in uso. Git impiega circa un secondo per ognuna.
#[derive(Debug, Default)]
pub struct SearchedPaths(VecDeque<(String, PositionSet)>);

impl SearchedPaths {
    /// Commit che cambiano un percorso, o `None` se non è ancora stato cercato.
    pub fn get(&self, path: &str) -> Option<&PositionSet> {
        let found = self.0.iter().find(|(known, _)| known == path);
        found.map(|(_, commits)| commits)
    }

    pub fn add(&mut self, path: String, commits: PositionSet) {
        self.0.push_front((path, commits));
        self.0.truncate(KEPT_PATHS);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}
