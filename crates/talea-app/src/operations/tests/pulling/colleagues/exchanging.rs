//! Come riceve e come invia, e come risolve i conflitti che trova.

use std::collections::BTreeSet;

use serde_json::json;

use super::checks::words;
use super::person::{Outcome, Person};
use crate::operations::tests::pulling::chance::{Dice, both_versions, one_version};

impl Person {
    pub async fn pull(&mut self, dice: &mut Dice) -> Outcome {
        let mut way = dice.pick(&["pull.merge", "pull.rebase"]).unwrap();
        // Ciò che si sa del remoto resta anche tornando indietro.
        let fetch = json!({ "remote": null, "isAutomatic": false });
        self.call("remote.fetch", fetch).await?;
        let before = self.bench.picture();
        let mut outcome = self.call(way, json!({})).await?;
        if outcome["kind"] == "rewritten" {
            // L'altro ha sostituito dei commit che aveva già inviato: come propone l'interfaccia, si riapplicano solo i
            // propri.
            way = "pull.rebase";
            let seen = json!({ "withdrawn": outcome["last"] });
            outcome = self.call(way, seen).await?;
        }
        let kind = outcome["kind"].as_str().unwrap().to_owned();
        match kind.as_str() {
            "up_to_date" => return Ok(format!("{way}: up to date")),
            "done" if !dice.is_lucky(20) => return Ok(format!("{way}: {outcome}")),
            "done" => {
                self.call("undo.last", json!({})).await?;
            }
            "conflicts" | "paused" if dice.is_lucky(25) => {
                self.call("paused.abort", json!({})).await?;
            }
            "conflicts" | "paused" => {
                self.settle().await?;
                return Ok(format!("{way}: {kind}, settled"));
            }
            _ => return Err(format!("{way} answers {outcome}")),
        }
        let after = self.bench.picture();
        if after != before {
            let only = |one: &[String], other: &[String]| {
                let lines = one.iter().flat_map(|part| part.lines());
                let other: BTreeSet<_> = other.iter().flat_map(|part| part.lines()).collect();
                lines
                    .filter(|line| !other.contains(line))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            let (gone, extra) = (only(&before, &after), only(&after, &before));
            return Err(format!(
                "{way}: {kind}, then back: gone {gone:?}, extra {extra:?}"
            ));
        }
        Ok(format!("{way}: {kind}, then back"))
    }

    /// In un file in conflitto sceglie una versione, e poi ci ripensa. Ciò che non si scontrava con nulla deve esserci
    /// lo stesso.
    async fn change_mind(&self, name: &str, shown: &str) -> Result<(), String> {
        if !shown.contains("<<<<<<<") {
            return Ok(());
        }
        let is_ours = shown.len().is_multiple_of(2);
        let side = if is_ours { "ours" } else { "theirs" };
        let choice = json!({ "path": name, "side": side });
        self.call("conflict.choose", choice).await?;
        let chosen = self.bench.text(name).unwrap_or_default();
        let missing = &words(&one_version(shown, is_ours)) - &words(&chosen);
        // L'elenco offre di riaprirlo finché c'è qualcosa in corso. Dopo un comando del terminale può non esserci più
        // nulla, e allora si torna indietro con Annulla.
        let status = self.bench.status().await;
        let mut resolved = status["resolved"].as_array().unwrap().iter();
        if resolved.any(|file| file["path"] == name) {
            let file = json!({ "path": name });
            self.call("conflict.reopen", file).await?;
        } else {
            self.call("undo.last", json!({})).await?;
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!("choosing {side} in {name} LOSES {missing:?}"))
        }
    }

    /// Risolve tutti i conflitti tenendo entrambe le versioni, finché non resta nulla in pausa.
    pub async fn settle(&mut self) -> Result<(), String> {
        for _ in 0..40 {
            if self
                .surprises
                .as_mut()
                .is_some_and(|dice| dice.is_lucky(20))
            {
                self.bench.restart().await;
            }
            for name in self.names(&["conflicted"]).await {
                let text = self.bench.text(&name).unwrap_or_default();
                self.change_mind(&name, &text).await?;
                self.bench.test.write(&name, &both_versions(&text));
                self.call("conflict.resolve", json!({ "path": name }))
                    .await?;
            }
            if self.bench.status().await["paused"].is_null() {
                return Ok(());
            }
            let outcome = self.call("paused.continue", json!({})).await?;
            if outcome["kind"] == "unchanged" {
                // Di quel commit non resta nulla: come propone l'interfaccia, si salta.
                self.call("paused.skip", json!({})).await?;
            }
        }
        Err("the pause never ends".to_owned())
    }

    /// Invia. Se non si può fa ciò che propone l'interfaccia: prima riceve, o sostituisce le vecchie versioni dei suoi
    /// commit.
    pub async fn push(&mut self, dice: &mut Dice) -> Outcome {
        let mut told = String::new();
        for _ in 0..12 {
            let input = json!({ "withTags": false });
            let outcome = self.call("push.branch", input).await?;
            let difference = &outcome["difference"];
            match outcome["kind"].as_str().unwrap() {
                "done" => return Ok(format!("{told}pushes {}", outcome["commits"])),
                "up_to_date" => return Ok(format!("{told}has nothing to push")),
                "behind" if difference["isOwnRewrite"] == true => {
                    let input = json!({
                        "branch": difference["branch"],
                        "remote": difference["to"]["remote"],
                        "name": difference["to"]["name"],
                        "seen": difference["commit"],
                    });
                    let outcome = self.call("push.overwrite", input).await?;
                    return match outcome["kind"].as_str() {
                        Some("done") => Ok(format!("{told}overwrites {}", difference["missing"])),
                        _ => Err(format!("overwriting answers {outcome}")),
                    };
                }
                "behind" => told = format!("{told}{}, ", self.pull(dice).await?),
                _ => return Err(format!("push answers {outcome}")),
            }
        }
        Err(format!("{told}and still cannot push"))
    }
}
