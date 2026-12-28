//! Le righe scritte da ognuno: dove si trovano, e quali mancano.

use std::collections::BTreeSet;
use std::process::Command;

use super::person::{Person, every_name};

/// Compaiono in ogni riga che scrivono.
pub const PEOPLE: [&str; 2] = ["ANNA", "BRUNO"];

/// Le righe uniche in un testo.
pub fn words(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for name in PEOPLE {
        let start = format!("{name}-");
        let places = text.match_indices(&start);
        found.extend(
            places.filter_map(|(at, _)| Some(text.get(at..at + start.len() + 4)?.to_owned())),
        );
    }
    found
}

impl Person {
    /// Righe in un commit, o in stage con `--cached`.
    pub fn registered(&self, place: &str) -> BTreeSet<String> {
        let output = Command::new("git")
            .args(["grep", "-h", "-E", "-e", "(ANNA|BRUNO)-", place])
            .current_dir(self.bench.test.work_tree())
            .envs(self.bench.test.variables())
            .output()
            .unwrap();
        words(&String::from_utf8_lossy(&output.stdout))
    }

    /// Ciò che non va, quando nulla è in pausa.
    pub fn look(&self) -> Vec<String> {
        let texts = every_name().filter_map(|name| self.bench.text(name));
        let folder = words(&texts.collect::<Vec<_>>().join("\n"));
        let mut problems = Vec::new();
        let mut lost = &self.written - &folder;
        if !lost.is_empty() {
            for number in 0..self.bench.stashes() {
                for parent in ["", "^2", "^3"] {
                    lost = &lost - &self.registered(&format!("stash@{{{number}}}{parent}"));
                }
            }
            for branch in self.unmerged() {
                lost = &lost - &self.registered(&branch);
            }
        }
        if !lost.is_empty() {
            problems.push(format!("LOST {lost:?}"));
        }
        // Le righe che ci sono nell'ultimo commit non le deve togliere il prossimo.
        let known = self.registered("HEAD");
        for (place, there) in [("folder", folder), ("stage", self.registered("--cached"))] {
            let taken = &known - &there;
            if !taken.is_empty() {
                problems.push(format!("the {place} TAKES AWAY {taken:?}"));
            }
        }
        problems
    }
}
