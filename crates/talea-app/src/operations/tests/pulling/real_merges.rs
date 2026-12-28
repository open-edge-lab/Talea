//! Le unioni di un progetto vero, rifatte come pull mentre c'è altro lavoro in corso. I commit devono dare lo stesso
//! risultato di `git merge`, e sopra devono esserci le mie modifiche: tutte, e nient'altro.

use std::collections::BTreeSet;
use std::env;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use serde_json::json;
use talea_testkit::TestRepository;

use super::chance::{Dice, both_versions};
use super::many::{Case, try_out_everything};
use crate::operations::tests::bench::Bench;

/// Quanti file cambio.
const CHANGED_FILES: usize = 5;

const NEW_FILE: &str = "written by me.txt";

struct RealMerge {
    /// Il progetto, che nessuno modifica.
    source: Arc<str>,
    /// Le due parti: la mia, e quella che arriva.
    ours: String,
    theirs: String,
    seed: u64,
}

impl RealMerge {
    /// Il mio branch, e quello del remoto. I commit restano nel progetto: qui ci sono solo i file.
    fn prepared(&self) -> TestRepository {
        let test = TestRepository::unborn();
        let objects = format!("{}/objects\n", self.source);
        let git = |arguments: &[&str]| test.git(arguments);
        git(&[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            "../team.git",
        ]);
        for folder in [
            test.work_tree().join(".git"),
            test.parent().join("team.git"),
        ] {
            let place = folder.join("objects/info");
            std::fs::create_dir_all(&place).unwrap();
            std::fs::write(place.join("alternates"), &objects).unwrap();
        }
        git(&[
            "--git-dir=../team.git",
            "update-ref",
            "refs/heads/main",
            &self.theirs,
        ]);
        git(&["reset", "--quiet", "--hard", &self.ours]);
        git(&["remote", "add", "origin", "../team.git"]);
        git(&["fetch", "--quiet", "origin"]);
        git(&["branch", "--quiet", "--set-upstream-to=origin/main"]);
        test
    }

    /// Aggiunge delle righe, qualcuna in stage: non toglie nulla, e quindi non deve sembrare che lo faccia. Preferisce i
    /// file che arriveranno cambiati. Restituisce quante sono.
    fn work(&self, test: &TestRepository) -> usize {
        let mut dice = Dice(self.seed);
        let range = format!("{}...{}", self.ours, self.theirs);
        let arriving = test.git(&["diff", "--name-only", "--diff-filter=M", &range]);
        let known = test.git(&["ls-files"]);
        let mut written = 0;
        for number in 0..CHANGED_FILES {
            let from = if number % 2 == 0 { &arriving } else { &known };
            let names: Vec<_> = from.lines().collect();
            let Some(name) = dice.pick(&names) else {
                continue;
            };
            let Some(content) = readable(test, name) else {
                continue;
            };
            let mut lines: Vec<_> = content.split_inclusive('\n').map(str::to_owned).collect();
            // Non in fondo: se manca l'ultimo a capo, aggiungerlo cambierebbe una riga.
            for _ in 0..=dice.roll(2) {
                lines.insert(dice.roll(lines.len()), format!("MINE-{written:04}\n"));
                written += 1;
            }
            test.write(name, &lines.concat());
            if dice.is_lucky(40) {
                test.git(&["add", "--force", "--", name]);
            }
        }
        test.write(NEW_FILE, &format!("MINE-{written:04}\n"));
        written + 1
    }
}

/// Il testo di un file, con almeno una riga. Niente se è un collegamento, o se non è testo.
fn readable(test: &TestRepository, name: &str) -> Option<String> {
    let place = test.work_tree().join(name);
    let is_file = std::fs::symlink_metadata(&place).ok()?.is_file();
    let content = String::from_utf8(std::fs::read(place).ok()?).ok()?;
    (is_file && !content.is_empty() && !content.contains(['\0', '\r'])).then_some(content)
}

/// Ciò che farebbe `git merge` da solo: la cartella che ne risulta, o niente se va in conflitto.
fn joined_by_git(test: &TestRepository) -> Option<String> {
    let merge = Command::new("git")
        .args(["merge", "--quiet", "--no-edit", "origin/main"])
        .current_dir(test.work_tree())
        .envs(test.variables())
        .output()
        .unwrap();
    let tree = || test.git(&["rev-parse", "HEAD^{tree}"]);
    merge.status.success().then(tree)
}

/// Quali delle mie righe ci sono, in tutti i file.
fn read_mine(bench: &Bench) -> BTreeSet<String> {
    // Anche quelli non tracciati: può esserlo un file che il collega ha eliminato, e che ho tenuto.
    let names = bench.test.git(&["ls-files", "-z", "--cached", "--others"]);
    let texts = names.split('\0').filter_map(|name| bench.text(name));
    let mine = texts.flat_map(|text| {
        let lines = text.lines().filter(|line| line.starts_with("MINE-"));
        lines.map(str::to_owned).collect::<Vec<_>>()
    });
    mine.collect()
}

/// Righe aggiunte e righe tolte, in tutto. Un file che non è testo conta come una riga tolta.
fn count_changes(bench: &Bench, arguments: &[&str]) -> (usize, usize) {
    let options = ["--numstat", "--no-renames"];
    let output = bench.test.git(&[arguments, &options].concat());
    output.lines().fold((0, 0), |(added, removed), line| {
        let mut numbers = line.split('\t').map(|number| number.parse().ok());
        let mut next = |unknown| numbers.next().flatten().unwrap_or(unknown);
        (added + next(0), removed + next(1))
    })
}

impl RealMerge {
    /// Che cosa non va dopo un pull riuscito. Risolvendo un conflitto si tengono anche le righe di prima: allora conta solo
    /// che ci siano le mie.
    fn check(bench: &Bench, expected: &str, written: usize, is_settled: bool) -> Vec<String> {
        let mut problems = Vec::new();
        if bench.test.git(&["rev-parse", "HEAD^{tree}"]) != expected {
            problems.push("the commits are not joined as git does".to_owned());
        }
        let known = read_mine(bench);
        if known.len() != written {
            problems.push(format!("{written} lines were mine, now {known:?}"));
        }
        if is_settled {
            return problems;
        }
        // I file nuovi `git diff` non li conta.
        let new = usize::from(bench.text(NEW_FILE).is_some());
        let (added, removed) = count_changes(bench, &["diff", "HEAD"]);
        if added + new != written || removed != 0 {
            let found = format!("{added}+{new} added, {removed} removed");
            problems.push(format!("{written} lines were mine: now {found}"));
        }
        let (_, removed) = count_changes(bench, &["diff", "--cached", "HEAD"]);
        if removed != 0 {
            problems.push(format!("the stage removes {removed} lines"));
        }
        problems
    }

    /// Tiene le righe di tutti, finché non c'è più nulla da scegliere.
    async fn settle(bench: &Bench) -> Result<(), String> {
        let status = bench.status().await;
        for file in status["conflicted"].as_array().unwrap() {
            let name = file["path"].as_str().unwrap();
            let text = bench.text(name).unwrap_or_default();
            bench.test.write(name, &both_versions(&text));
            let resolved = bench
                .try_call("conflict.resolve", json!({ "path": name }))
                .await;
            resolved.map_err(|code| format!("{name} cannot be resolved: {code:?}"))?;
        }
        let done = bench.try_call("paused.continue", json!({})).await;
        done.map(drop)
            .map_err(|code| format!("cannot go on: {code:?}"))
    }
}

impl Case for RealMerge {
    fn name(&self) -> String {
        format!("{} with {}, seed {}", self.ours, self.theirs, self.seed)
    }

    async fn run(&self) -> Vec<String> {
        let expected = joined_by_git(&self.prepared());
        let test = self.prepared();
        let written = self.work(&test);
        let bench = Bench::trusting(test).await;
        let before = bench.picture();
        let outcome = match bench.try_call("pull.merge", json!({})).await {
            Ok(outcome) => outcome,
            Err(code) => return vec![format!("the pull answers {code:?}")],
        };
        let paused = bench.status().await["paused"]["kind"].clone();
        let mut problems = Vec::new();
        let back = match (outcome["kind"].as_str(), &expected) {
            (Some("done"), Some(expected)) => {
                problems = Self::check(&bench, expected, written, false);
                "undo.last"
            }
            (Some("conflicts"), Some(expected)) if paused == "work_return" => {
                if let Err(problem) = Self::settle(&bench).await {
                    return vec![problem];
                }
                problems = Self::check(&bench, expected, written, true);
                "undo.last"
            }
            (Some("conflicts" | "paused"), None) if paused == "merge" => "paused.abort",
            _ => {
                return vec![format!(
                    "{outcome}, but git joins them: {}",
                    expected.is_some()
                )];
            }
        };
        match bench.try_call(back, json!({})).await {
            // Ciò che ho scritto per risolvere i conflitti resta in uno stash.
            Ok(answer) if answer["areChoicesStashed"] == true => {
                bench.test.git(&["stash", "drop", "--quiet"]);
            }
            Ok(_) => {}
            Err(code) => problems.push(format!("{back} answers {code:?}")),
        }
        if bench.picture() != before {
            problems.push(format!("not as before, after {back}"));
        }
        problems
    }
}

/// Le unioni in cui le due parti sono andate avanti ognuna per conto suo.
fn read_merges(source: &str) -> Vec<RealMerge> {
    let git = |arguments: &[&str]| {
        let output = Command::new("git")
            .args(["-C", source])
            .args(arguments)
            .output();
        String::from_utf8(output.unwrap().stdout).unwrap()
    };
    let shared: Arc<str> = source.into();
    let merges = git(&[
        "rev-list",
        "--merges",
        "--parents",
        "--max-parents=2",
        "HEAD",
    ]);
    let merges = merges.lines().enumerate().filter_map(|(number, line)| {
        let [_, one, other] = line.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        let base = git(&["merge-base", one, other]);
        if [one, other, ""].contains(&base.trim()) {
            return None;
        }
        // A volte ricevo poco e a volte molto.
        let (ours, theirs) = if number % 2 == 0 {
            (one, other)
        } else {
            (other, one)
        };
        Some(RealMerge {
            source: Arc::clone(&shared),
            ours: ours.to_owned(),
            theirs: theirs.to_owned(),
            seed: u64::try_from(number).unwrap(),
        })
    });
    merges.collect()
}

/// `PROJECT` è la cartella `.git` di un progetto con molte unioni, per esempio un clone di `psf/requests`.
#[test]
#[ignore = "needs a project with many merges, in PROJECT"]
fn merges_of_a_real_project() {
    let source = env::var("PROJECT").expect("PROJECT");
    assert!(Path::new(&source).join("objects").is_dir(), "{source}");
    let merges = read_merges(&source);
    println!("FOUND {} merges", merges.len());
    try_out_everything(merges);
}
