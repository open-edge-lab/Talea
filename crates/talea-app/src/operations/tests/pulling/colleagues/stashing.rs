//! Mettere da parte tutto e riprenderlo, anche quando nel frattempo i file sono cambiati.

use serde_json::{Value, json};

use super::person::{Outcome, Person};
use crate::operations::tests::pulling::chance::Dice;

impl Person {
    async fn put_everything_aside(&self) -> Outcome {
        let changed = self.names(&["staged", "unstaged", "untracked"]).await;
        if changed.is_empty() {
            return Ok("has nothing to put aside".to_owned());
        }
        self.call("stash.push", json!({ "message": null })).await?;
        Ok("puts everything aside".to_owned())
    }

    /// Mette da parte tutto, o riprende ciò che aveva messo da parte.
    pub async fn stash(&mut self) -> Outcome {
        if self.bench.stashes() == 0 {
            return self.put_everything_aside().await;
        }
        let stash = self.bench.test.git(&["rev-parse", "stash@{0}"]);
        let stash = json!({ "stash": stash });
        let mut outcome = self.take_back(&stash).await?;
        if outcome["kind"] == "blocked" {
            // Ha già cambiato gli stessi file: prima li registra.
            self.commit().await?;
            self.commit().await?;
            outcome = self.take_back(&stash).await?;
        }
        let kind = outcome["kind"].as_str().unwrap();
        if kind == "blocked" {
            self.join_by_hand(&outcome["files"], &stash).await?;
        }
        Ok(format!("takes back: {kind}"))
    }

    /// Mette da parte anche se ha già messo da parte altro, o riprende tenendo per prudenza anche la copia.
    pub async fn stash_and_keep(&mut self, dice: &mut Dice) -> Outcome {
        let known = self.bench.stashes();
        if known < 3 && dice.is_lucky(50) {
            return self.put_everything_aside().await;
        }
        if known == 0 {
            return Ok("has nothing to take back".to_owned());
        }
        let place = format!("stash@{{{}}}", dice.roll(known));
        let stash = self.bench.test.git(&["rev-parse", &place]);
        let outcome = self.call("stash.apply", json!({ "stash": stash })).await?;
        if outcome["kind"] == "conflicts" {
            self.settle().await?;
        }
        Ok(format!("takes back a copy of {place}: {}", outcome["kind"]))
    }

    /// Dove si scontrano tiene tutte e due le versioni.
    async fn take_back(&mut self, stash: &Value) -> Result<Value, String> {
        let outcome = self.call("stash.pop", stash.clone()).await?;
        if outcome["kind"] == "conflicts" {
            self.settle().await?;
        }
        // Resta anche quando in stage non può tornare la versione che c'era: nella cartella c'è quella più recente.
        if outcome["kind"] == "conflicts" || outcome["isWorkStashed"] == true {
            self.call("stash.drop", stash.clone()).await?;
        }
        Ok(outcome)
    }

    /// Un file nuovo era da parte, e nel frattempo ne è nato un altro con lo stesso nome: lo toglie, riprende il suo, e
    /// ci ricopia le righe dell'altro.
    async fn join_by_hand(&mut self, files: &Value, stash: &Value) -> Result<(), String> {
        let names = files.as_array().unwrap().iter();
        let names = names.map(|name| name.as_str().unwrap());
        let texts: Vec<_> = names
            .map(|name| (name, self.bench.text(name).unwrap()))
            .collect();
        for (name, _) in &texts {
            std::fs::remove_file(self.bench.test.work_tree().join(name)).unwrap();
        }
        self.commit().await?;
        let outcome = self.take_back(stash).await?;
        if outcome["kind"] == "blocked" {
            return Err(format!("a stash cannot be taken back at all: {outcome}"));
        }
        for (name, text) in texts {
            let back = self.bench.text(name).unwrap_or_default();
            self.bench.test.write(name, &(back + &text));
        }
        Ok(())
    }
}
