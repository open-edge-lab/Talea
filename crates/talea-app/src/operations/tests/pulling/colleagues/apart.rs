//! Un branch proprio accanto a quello comune: ci si passa e si torna, ci si lavora, se ne porta indietro il lavoro.

use serde_json::{Value, json};

use super::person::{Outcome, Person};
use crate::operations::tests::pulling::chance::Dice;

impl Person {
    /// Passa a un altro branch e torna, portandosi dietro ciò che non ha ancora registrato.
    pub async fn go_and_come_back(&mut self, dice: &mut Dice) -> Outcome {
        self.commits += 1;
        let name = format!("side-{}", self.commits);
        let git = |arguments: &[&str]| self.bench.test.git(arguments);
        let starts = [
            git(&["rev-parse", "HEAD"]),
            git(&["rev-parse", "origin/main"]),
            git(&["merge-base", "HEAD", "origin/main"]),
        ];
        let start = &starts[dice.roll(starts.len())];
        let create = json!({ "name": name, "start": start });
        let gone = self.switch("branch.create", create, "switch").await?;
        let written = if dice.is_lucky(50) {
            self.write(dice)
        } else {
            "looks around".to_owned()
        };
        let back = self.come_back().await?;
        Ok(format!("goes to {name}: {gone}, {written}, {back}"))
    }

    /// Annullando un salto si può ritrovare in un altro branch.
    pub async fn come_back(&mut self) -> Outcome {
        if self.bench.test.git(&["branch", "--show-current"]) == "main" {
            return Ok("is on main".to_owned());
        }
        let main = json!({ "name": "main" });
        let back = self.switch("branch.switch", main, "localChanges").await?;
        Ok(format!("back on main: {back}"))
    }

    /// Le modifiche d'intralcio si mettono da parte solo se serve, come propone l'interfaccia.
    async fn switch(&self, operation: &str, mut input: Value, key: &str) -> Outcome {
        for local_changes in ["keep", "put_aside"] {
            input[key] = json!(local_changes);
            let outcome = self.call(operation, input.clone()).await?;
            match outcome["kind"].as_str() {
                Some("done") => return Ok(format!("{local_changes} {outcome}")),
                Some("blocked") => {}
                _ => return Err(format!("{operation} answers {outcome}")),
            }
        }
        Err(format!("{operation} is always blocked"))
    }

    /// Un commit in un branch suo, che poi unisce a quello comune o su cui riparte.
    pub async fn work_apart(&mut self, dice: &mut Dice) -> Outcome {
        self.commits += 1;
        let name = format!("apart-{}", self.commits);
        let start = dice.pick(&["HEAD", "origin/main"]).unwrap();
        let start = self.bench.test.git(&["rev-parse", start]);
        let create = json!({ "name": name, "start": start });
        let gone = self.switch("branch.create", create, "switch").await?;
        let written = self.write(dice);
        let registered = self.commit().await?;
        let back = self.come_back().await?;
        let branch = json!({ "kind": "local", "name": name });
        let (operation, input) = if dice.is_lucky(70) {
            ("merge.start", json!({ "branch": branch }))
        } else {
            ("rebase.start", json!({ "onto": branch }))
        };
        let joined = self.combine(operation, input, dice).await?;
        Ok(format!(
            "goes to {name}: {gone}, {written}, {registered}, {back}, {joined}"
        ))
    }

    /// I suoi branch con del lavoro che in quello comune non c'è: succede annullando l'unione.
    pub fn unmerged(&self) -> Vec<String> {
        let apart = ["--list", "apart-*", "--format=%(refname:short)"];
        let list = ["branch", "--no-merged", "HEAD"].into_iter().chain(apart);
        let list = self.bench.test.git(&list.collect::<Vec<_>>());
        list.lines().map(str::to_owned).collect()
    }

    /// Alla fine porta nel branch comune anche quel lavoro.
    pub async fn bring_everything_back(&mut self, dice: &mut Dice) -> Outcome {
        let mut told = Vec::new();
        for name in self.unmerged() {
            let branch = json!({ "branch": { "kind": "local", "name": name } });
            told.push(self.combine("merge.start", branch, dice).await?);
        }
        Ok(format!("brings back {told:?}"))
    }

    /// Copia un commit che l'altro ha già inviato, prima di riceverlo.
    pub async fn copy(&mut self, dice: &mut Dice) -> Outcome {
        let fetch = json!({ "remote": null, "isAutomatic": false });
        self.call("remote.fetch", fetch).await?;
        let known = ["rev-list", "--no-merges", "HEAD..origin/main"];
        let known = self.bench.test.git(&known);
        let Some(commit) = dice.pick(&known.lines().collect::<Vec<_>>()) else {
            return Ok("has nothing to copy".to_owned());
        };
        let input = json!({ "commit": commit });
        self.combine("commit.cherry_pick", input, dice).await
    }

    /// Porta altri commit nel branch comune. Se si ferma sui conflitti a volte rinuncia, e tutto deve tornare com'era:
    /// poi lo rifà, e li risolve.
    async fn combine(&mut self, operation: &str, input: Value, dice: &mut Dice) -> Outcome {
        let before = self.bench.picture();
        let first = self.begin(operation, input.clone()).await?;
        if first != "conflicts" && first != "paused" {
            return Ok(format!("{operation}: {first}"));
        }
        if dice.is_lucky(75) {
            self.settle().await?;
            return Ok(format!("{operation}: {first}, settled"));
        }
        self.call("paused.abort", json!({})).await?;
        if self.bench.picture() != before {
            return Err(format!("{operation}: {first}, then back but not as it was"));
        }
        let again = self.begin(operation, input).await?;
        self.settle().await?;
        Ok(format!("{operation}: {first}, then back, {again}, settled"))
    }

    /// Le modifiche d'intralcio si mettono da parte solo se serve, come propone l'interfaccia.
    async fn begin(&self, operation: &str, mut input: Value) -> Outcome {
        for local_changes in ["keep", "put_aside"] {
            input["localChanges"] = json!(local_changes);
            let outcome = self.call(operation, input.clone()).await?;
            match outcome["kind"].as_str().unwrap() {
                "blocked" => {}
                "refused" => return Err(format!("{operation} answers {outcome}")),
                kind => return Ok(kind.to_owned()),
            }
        }
        Err(format!("{operation} is always blocked"))
    }
}
