//! Ciò che in un giorno di lavoro succede meno spesso, e cambia la storia sotto a uno stash o a un pull: commit
//! corretti, file spostati, comandi dal terminale, Talea chiusa e riaperta.

use std::fs;

use serde_json::json;

use super::person::{MOVED, Outcome, Person};
use crate::operations::tests::pulling::chance::Dice;

/// Come lo si fa dal terminale.
const PULLS: [&[&str]; 3] = [
    &["pull", "--no-edit", "--no-rebase"],
    &["pull", "--no-edit", "--no-rebase", "--autostash"],
    &["pull", "--rebase", "--autostash"],
];

impl Person {
    pub async fn act_rarely(&mut self, dice: &mut Dice) -> Outcome {
        match dice.roll(100) {
            0..14 => self.amend().await,
            14..34 => self.rename(dice).await,
            34..44 => self.go_and_come_back(dice).await,
            44..52 => Ok(self.undo_from_the_terminal(dice)),
            52..66 => self.pull_from_the_terminal(dice).await,
            66..76 => self.stash_and_keep(dice).await,
            76..86 => self.work_apart(dice).await,
            86..92 => self.copy(dice).await,
            _ => {
                self.bench.restart().await;
                Ok("closes Talea and opens it again".to_owned())
            }
        }
    }

    /// L'ultimo commit è suo, e non è un'unione.
    fn has_own_commit(&self) -> bool {
        let last = self.bench.test.git(&["log", "-1", "--format=%ae %p"]);
        last.starts_with(self.name) && last.split(' ').count() == 2
    }

    /// Corregge il suo ultimo commit con ciò che è in stage, anche se lo aveva già inviato.
    async fn amend(&mut self) -> Outcome {
        if !self.has_own_commit() {
            return Ok("has no commit to amend".to_owned());
        }
        self.commits += 1;
        let message = format!("{} {}", self.name, self.commits);
        self.call("commit.amend", json!({ "message": message }))
            .await?;
        Ok(format!("amends a commit as {message}"))
    }

    /// Sposta un file con tutto ciò che contiene. Lo spostamento resta in stage, o lo registra subito.
    async fn rename(&mut self, dice: &mut Dice) -> Outcome {
        let ways = MOVED.into_iter();
        let ways = ways.flat_map(|(one, other)| [(one, other), (other, one)]);
        let is_there = |name: &str| self.bench.text(name).is_some();
        let ways: Vec<_> = ways
            .filter(|(from, to)| is_there(from) && !is_there(to))
            .collect();
        let Some((from, to)) = dice.pick(&ways) else {
            return Ok("has nothing to move".to_owned());
        };
        let folder = self.bench.test.work_tree().join(to);
        fs::create_dir_all(folder.parent().unwrap()).unwrap();
        self.bench.terminal(&["mv", from, to]);
        let told = if dice.is_lucky(40) {
            "commits nothing".to_owned()
        } else {
            self.commit().await?
        };
        Ok(format!("moves {from} to {to}, {told}"))
    }

    fn undo_from_the_terminal(&self, dice: &mut Dice) -> String {
        if !self.has_own_commit() {
            return "has no commit to undo".to_owned();
        }
        let way = dice.pick(&["--soft", "--mixed"]).unwrap();
        self.bench.test.git(&["reset", "--quiet", way, "HEAD~1"]);
        format!("types git reset {way} HEAD~1")
    }

    /// Comincia dal terminale: se si ferma sui conflitti finisce con Talea, o ci rinuncia.
    async fn pull_from_the_terminal(&mut self, dice: &mut Dice) -> Outcome {
        let way = dice.pick(&PULLS).unwrap();
        self.bench.terminal(way);
        let is_paused = !self.bench.status().await["paused"].is_null();
        let told = if is_paused && dice.is_lucky(25) {
            self.call("paused.abort", json!({})).await?;
            "and gives it up in Talea"
        } else {
            // Rimettendo ciò che aveva messo da parte git può lasciare dei conflitti anche senza nulla in pausa.
            self.settle().await?;
            "and settles what is left in Talea"
        };
        Ok(format!("types git {}, {told}", way.join(" ")))
    }
}
