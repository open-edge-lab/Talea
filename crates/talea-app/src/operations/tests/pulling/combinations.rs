//! Ogni tipo di lavoro non ancora in un commit contro ogni tipo di novità in arrivo, in tutti i modi di riceverla.
//! Nessuna riga deve sparire, né mia né del collega, e tornando indietro tutto è come prima.

use serde_json::json;

use super::author::Author;
use super::encounter::{Encounter, Relation};
use super::many::{Case, try_out, try_out_everything};
use super::shapes::{Change, MINE, THEIRS};
use super::trial::Trial;
use crate::operations::tests::bench::Bench;

impl Case for Encounter {
    fn name(&self) -> String {
        self.name()
    }

    async fn run(&self) -> Vec<String> {
        let bench = Bench::trusting(self.prepared()).await;
        // Ciò che si sa del remoto resta anche tornando indietro.
        let input = json!({ "remote": null, "isAutomatic": false });
        bench.call("remote.fetch", input).await;
        let pull = (self.relation.operation(), self.relation.input(&bench.test));
        let mut trial = Trial::new(bench, pull, self.joins_by_line());
        let outcome = trial.pull().await;
        let kind = outcome
            .as_ref()
            .and_then(|outcome| outcome["kind"].as_str());
        match kind {
            Some("done" | "up_to_date") => trial.look(None).await,
            Some("conflicts" | "paused") => {
                trial.abandon().await;
                for author in [Author::Me, Author::Colleague, Author::Both] {
                    if trial.pull().await.is_some() {
                        trial.choose(author).await;
                    }
                }
            }
            Some(other) => trial.problems.push(format!("unexpected answer: {other}")),
            None => trial.compare("refused"),
        }
        trial.problems
    }
}

fn every_encounter() -> Vec<Encounter> {
    let pairs = THEIRS.iter().flat_map(|theirs| {
        let works = MINE.iter().map(move |mine| (*mine, *theirs));
        works.filter(|(_, theirs)| can_exist(*theirs))
    });
    let encounters = pairs.flat_map(|(mine, theirs)| {
        Relation::ALL.map(|relation| Encounter {
            mine,
            theirs,
            relation,
        })
    });
    encounters.collect()
}

/// Due nomi che cambiano solo nelle maiuscole, dove il disco non le distingue, sono lo stesso file.
fn can_exist(theirs: Change) -> bool {
    theirs.0 != "only the case" || !cfg!(any(windows, target_os = "macos"))
}

/// Alcuni, sempre gli stessi, scelti in modo da toccare ogni tipo di modifica.
#[test]
fn some_changes_against_some_arrivals() {
    let encounters = every_encounter().into_iter().step_by(149);
    try_out(encounters.collect(), 2);
}

#[test]
#[ignore = "every combination takes minutes: before a release"]
fn every_change_against_every_arrival() {
    try_out_everything(every_encounter());
}
