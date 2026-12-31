//! Ciò che l'utente ha composto per risolvere dei conflitti. Finché non è in un commit non c'è in nessun altro posto, e
//! annullando si deve ritrovare.

use std::collections::BTreeSet;
use std::process::Command;

use serde_json::Value;

use crate::operations::tests::bench::Bench;

const TITLE: &str = "Talea: what you wrote to solve the conflicts";

/// File che non sono in nessun commit, con ciò che git ne registrerebbe.
pub struct ComposedFiles(Vec<(String, String)>);

impl ComposedFiles {
    /// Quelli con questi nomi, come sono adesso.
    pub fn now(bench: &Bench, names: &BTreeSet<String>) -> Self {
        let files = names.iter().filter_map(|name| {
            let content = in_folder(bench, name)?;
            let is_committed = registered(bench, "HEAD", name).as_ref() == Some(&content);
            (!is_committed).then(|| (name.clone(), content))
        });
        Self(files.collect())
    }

    /// Che cosa non va dopo aver annullato. Ciò che non è tornato nella cartella dev'essere in uno stash, e Talea deve
    /// dirlo. Quello stash poi si toglie: tutto il resto è come prima di cominciare.
    pub fn look_for(&self, bench: &Bench, undone: &Value) -> Vec<String> {
        let files = self.0.iter();
        let gone: Vec<_> = files
            .filter(|(name, content)| in_folder(bench, name).as_ref() != Some(content))
            .collect();
        if undone["areChoicesStashed"] != true {
            let lost = gone.iter().map(|(name, _)| name);
            return lost
                .map(|name| format!("what was composed in {name} is LOST, and nobody says it"))
                .collect();
        }
        let title = ask(bench, &["log", "-1", "--format=%s", "stash@{0}"]).unwrap_or_default();
        if !title.ends_with(TITLE) {
            return vec![format!("what was composed is not in the stash {title:?}")];
        }
        let is_kept = |(name, content): &(String, String)| {
            let mut places = ["stash@{0}", "stash@{0}^3"].iter();
            places.any(|place| registered(bench, place, name).as_ref() == Some(content))
        };
        let lost = gone.iter().filter(|file| !is_kept(file));
        let mut problems: Vec<_> = lost
            .map(|(name, _)| format!("what was composed in {name} is LOST: its stash has another"))
            .collect();
        if gone.is_empty() {
            problems.push("a stash that nobody needs".to_owned());
        }
        bench.test.git(&["stash", "drop", "--quiet"]);
        problems
    }
}

fn in_folder(bench: &Bench, name: &str) -> Option<String> {
    ask(bench, &["hash-object", "--", name])
}

fn registered(bench: &Bench, commit: &str, name: &str) -> Option<String> {
    let place = format!("{commit}:{name}");
    ask(bench, &["rev-parse", "--verify", "--quiet", &place])
}

/// La risposta di git. Niente se ciò che si cerca non c'è.
fn ask(bench: &Bench, arguments: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(bench.test.work_tree())
        .envs(bench.test.variables())
        .output()
        .unwrap();
    let answer = String::from_utf8_lossy(&output.stdout);
    output.status.success().then(|| answer.trim().to_owned())
}
