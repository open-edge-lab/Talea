//! Una delle due persone: ciò che può fare, e ciò che deve ritrovare.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::checks::words;
use crate::operations::tests::bench::Bench;
use crate::operations::tests::pulling::chance::Dice;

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

/// File che si possono spostare, avanti e indietro.
pub const MOVED: [(&str, &str); 2] = [("a.txt", "moved/a.txt"), ("docs/c.txt", "docs/moved.txt")];

/// Tutti i nomi che un file può avere.
pub fn every_name() -> impl Iterator<Item = &'static str> {
    FILES.into_iter().chain(MOVED.map(|(_, moved)| moved))
}

/// Vero se sono lo stesso file, o i due nomi di uno che si è spostato: metterne in stage uno solo vorrebbe dire
/// eliminarlo.
fn go_together(one: &str, other: &str) -> bool {
    let is_pair = |(from, to)| (one == from && other == to) || (one == to && other == from);
    one == other || MOVED.into_iter().any(is_pair)
}

pub struct Person {
    pub name: &'static str,
    pub bench: Bench,
    /// Le righe che ha scritto.
    pub written: BTreeSet<String>,
    /// Se c'è, Talea può anche chiudersi mentre risolve dei conflitti.
    pub surprises: Option<Dice>,
    pub commits: usize,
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
            surprises: None,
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
        every_name().filter(is_there).collect()
    }

    pub fn write(&mut self, dice: &mut Dice) -> String {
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

    /// Nomi dei file di una parte dello stato. Come nell'interfaccia, di uno spostato ci sono tutti e due: togliendo
    /// dallo stage solo quello nuovo ci resterebbe l'eliminazione.
    pub async fn names(&self, parts: &[&str]) -> Vec<String> {
        let status = self.bench.status().await;
        let files = parts
            .iter()
            .flat_map(|part| status[part].as_array().unwrap().clone());
        let mut names = BTreeSet::new();
        for file in files {
            // Di quelli nuovi c'è solo il nome.
            names.insert(file["path"].as_str().or(file.as_str()).unwrap().to_owned());
            names.extend(file["change"]["from"].as_str().map(str::to_owned));
        }
        names.into_iter().collect()
    }

    async fn stage(&mut self, dice: &mut Dice) -> Outcome {
        let names = self.names(&["unstaged", "untracked"]).await;
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let Some(name) = dice.pick(&names) else {
            return Ok("has nothing to stage".to_owned());
        };
        let whole = names.iter().filter(|other| go_together(name, other));
        let files = json!({ "files": whole.collect::<Vec<_>>() });
        self.call("stage.files", files).await?;
        Ok(format!("stages {name}"))
    }

    async fn unstage(&mut self, dice: &mut Dice) -> Outcome {
        let names = self.names(&["staged"]).await;
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let Some(name) = dice.pick(&names) else {
            return Ok("has nothing in stage".to_owned());
        };
        let whole = names.iter().filter(|other| go_together(name, other));
        let files = json!({ "files": whole.collect::<Vec<_>>() });
        self.call("unstage.files", files).await?;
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

    /// Se nel frattempo ha scritto altro può non essere possibile: allora non cambia nulla.
    async fn undo(&mut self) -> Outcome {
        let next = self.bench.next_undo().await;
        if next.is_null() {
            return Ok("has nothing to undo".to_owned());
        }
        let before = self.bench.picture();
        match self.call("undo.last", json!({})).await {
            Ok(_) => {
                // Se annulla la scelta fatta su un conflitto, il conflitto torna.
                if !self.names(&["conflicted"]).await.is_empty() {
                    self.settle().await?;
                }
                Ok(format!("undoes {next}"))
            }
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
