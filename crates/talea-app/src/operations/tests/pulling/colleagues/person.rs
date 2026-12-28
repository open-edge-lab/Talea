//! Una delle due persone: ciò che può fare, e ciò che deve ritrovare.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::checks::words;
use crate::operations::tests::bench::Bench;
use crate::operations::tests::pulling::chance::{Dice, both_versions, one_version};

/// I primi ci sono dall'inizio. Gli altri li può creare chiunque, anche tutti e due insieme.
pub const FILES: [&str; 7] = [
    "a.txt",
    "b.txt",
    "docs/c.txt",
    "docs/d.txt",
    "notes-1.txt",
    "notes-2.txt",
    "docs/notes-3.txt",
];
pub const FIRST_FILES: usize = 4;

pub struct Person {
    pub name: &'static str,
    pub bench: Bench,
    /// Le righe che ha scritto.
    pub written: BTreeSet<String>,
    commits: usize,
}

/// Che cosa ha fatto, o che cosa non va.
pub type Outcome = Result<String, String>;

impl Person {
    pub async fn new(name: &'static str, test: TestRepository) -> Self {
        // Talea deve distinguere i loro commit.
        test.git(&["config", "user.email", &format!("{name}@example.com")]);
        Self {
            name,
            bench: Bench::trusting(test).await,
            written: BTreeSet::new(),
            commits: 0,
        }
    }

    pub async fn call(&self, operation: &str, input: Value) -> Result<Value, String> {
        let answer = self.bench.try_call(operation, input).await;
        answer.map_err(|code| format!("{operation} answers {code:?}"))
    }

    fn new_line(&mut self) -> String {
        let line = format!("{}-{:04}", self.name, self.written.len());
        self.written.insert(line.clone());
        line
    }

    fn files(&self) -> Vec<&'static str> {
        let is_there = |name: &&str| self.bench.text(name).is_some();
        FILES.into_iter().filter(is_there).collect()
    }

    fn write(&mut self, dice: &mut Dice) -> String {
        let name = dice.pick(&self.files()).unwrap();
        let text = self.bench.text(name).unwrap();
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        let place = dice.roll(lines.len() + 1);
        let new = self.new_line();
        let is_replacing = dice.is_lucky(60);
        match lines.get_mut(place) {
            Some(line) if is_replacing && words(line).is_empty() => line.clone_from(&new),
            _ => lines.insert(place, new.clone()),
        }
        self.bench.test.write(name, &(lines.join("\n") + "\n"));
        format!("writes {new} in {name}")
    }

    fn create(&mut self, dice: &mut Dice) -> String {
        let missing = FILES.iter().skip(FIRST_FILES);
        let missing: Vec<_> = missing
            .filter(|name| self.bench.text(name).is_none())
            .copied()
            .collect();
        let Some(name) = dice.pick(&missing) else {
            return self.write(dice);
        };
        let new = self.new_line();
        self.bench.test.write(name, &format!("{new}\n"));
        format!("creates {name} with {new}")
    }

    /// Nomi dei file di una parte dello stato.
    pub async fn names(&self, parts: &[&str]) -> Vec<String> {
        let status = self.bench.status().await;
        let files = parts
            .iter()
            .flat_map(|part| status[part].as_array().unwrap().clone());
        // Di quelli nuovi c'è solo il nome.
        let name = |file: Value| file["path"].as_str().or(file.as_str()).unwrap().to_owned();
        let names: BTreeSet<_> = files.map(name).collect();
        names.into_iter().collect()
    }

    async fn stage(&mut self, dice: &mut Dice) -> Outcome {
        let names = self.names(&["unstaged", "untracked"]).await;
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let Some(name) = dice.pick(&names) else {
            return Ok("has nothing to stage".to_owned());
        };
        self.call("stage.files", json!({ "files": [name] })).await?;
        Ok(format!("stages {name}"))
    }

    async fn unstage(&mut self, dice: &mut Dice) -> Outcome {
        let names = self.names(&["staged"]).await;
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let Some(name) = dice.pick(&names) else {
            return Ok("has nothing in stage".to_owned());
        };
        self.call("unstage.files", json!({ "files": [name] }))
            .await?;
        Ok(format!("unstages {name}"))
    }

    /// Ciò che è in stage o, se non c'è nulla, tutto.
    pub async fn commit(&mut self) -> Outcome {
        let is_ready = !self.names(&["staged"]).await.is_empty();
        let files = if is_ready {
            Vec::new()
        } else {
            self.names(&["unstaged", "untracked"]).await
        };
        if !is_ready && files.is_empty() {
            return Ok("has nothing to commit".to_owned());
        }
        self.commits += 1;
        let message = format!("{} {}", self.name, self.commits);
        self.call(
            "commit.create",
            json!({ "message": message, "files": files }),
        )
        .await?;
        Ok(format!("commits {files:?}, staged: {is_ready}"))
    }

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
            outcome = self.call(way, json!({})).await?;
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
        self.call("conflict.reopen", json!({ "path": name }))
            .await?;
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!("choosing {side} in {name} LOSES {missing:?}"))
        }
    }

    /// Risolve tutti i conflitti tenendo entrambe le versioni, finché non resta nulla in pausa.
    pub async fn settle(&self) -> Result<(), String> {
        for _ in 0..40 {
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
            self.call("paused.continue", json!({})).await?;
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

    /// Se nel frattempo ha scritto altro può non essere possibile: allora non cambia nulla.
    async fn undo(&mut self) -> Outcome {
        let next = self.bench.next_undo().await;
        if next.is_null() {
            return Ok("has nothing to undo".to_owned());
        }
        let before = self.bench.picture();
        match self.call("undo.last", json!({})).await {
            Ok(_) => Ok(format!("undoes {next}")),
            Err(refusal) if self.bench.picture() == before => Ok(format!("{refusal} for {next}")),
            Err(refusal) => Err(format!("{refusal} for {next}, and something changed")),
        }
    }

    pub async fn act(&mut self, dice: &mut Dice) -> Outcome {
        match dice.roll(100) {
            0..38 => Ok(self.write(dice)),
            38..44 => Ok(self.create(dice)),
            44..52 => self.stage(dice).await,
            52..54 => self.unstage(dice).await,
            54..68 => self.commit().await,
            68..84 => self.pull(dice).await,
            84..92 => self.push(dice).await,
            92..95 => self.stash().await,
            _ => self.undo().await,
        }
    }
}
