//! Che cosa può andare storto a metà di un'operazione.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use talea_git::faults::{Fault, Step};

use super::trial::missing_words;
use crate::operations::tests::bench::Bench;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// Talea si chiude.
    Closes,
    /// Un comando non parte, o un file non si può scrivere.
    Fails,
    /// Un comando finisce, ma Talea non lo viene a sapere.
    LosesAnswer,
    /// L'utente aggiunge una riga a un file.
    Writes(&'static str),
    /// L'utente mette in stage un file nuovo, dal terminale.
    Stages,
    /// L'utente crea un commit, dal terminale.
    Commits,
    /// Un altro programma tiene aperto un file.
    #[cfg(windows)]
    Holds(&'static str),
}

impl Trouble {
    /// Quelli che ha senso provare a un passo. Leggere non cambia nulla: chiudersi lì è come farlo al passo dopo. Ma
    /// fra ciò che si è letto e ciò che si fa dopo, l'utente può scrivere o creare un commit.
    pub fn at(step: Step) -> &'static [Self] {
        match step {
            Step::Reading => &[Self::Fails, Self::Writes("shared.txt"), Self::Commits],
            Step::Writing => &[
                Self::Closes,
                Self::Fails,
                Self::Writes("shared.txt"),
                Self::Writes("new.txt"),
            ],
            Step::Changing => &[
                Self::Closes,
                Self::Fails,
                Self::LosesAnswer,
                Self::Writes("shared.txt"),
                Self::Writes("other.txt"),
                Self::Writes("later.txt"),
                Self::Stages,
                Self::Commits,
                #[cfg(windows)]
                Self::Holds("shared.txt"),
            ],
        }
    }

    /// Vero se alla fine i file non possono essere come se nulla fosse successo.
    pub fn changes_files(self) -> bool {
        matches!(self, Self::Writes(_) | Self::Stages | Self::Commits)
    }
}

/// Ciò che è successo intanto, e che cosa va ritrovato dopo.
pub struct Troubled {
    words: BTreeSet<String>,
    folder: PathBuf,
    variables: Vec<(&'static str, OsString)>,
    meanwhile: Arc<Mutex<Meanwhile>>,
}

#[derive(Default)]
struct Meanwhile {
    words: BTreeSet<String>,
    has_committed: bool,
    held: Option<File>,
}

impl Troubled {
    pub fn new(bench: &Bench, words: BTreeSet<String>) -> Self {
        Self {
            words,
            folder: bench.test.work_tree().to_owned(),
            variables: bench.test.variables(),
            meanwhile: Arc::default(),
        }
    }

    pub fn fault(&self, trouble: Trouble) -> Fault {
        let (folder, variables) = (self.folder.clone(), self.variables.clone());
        let meanwhile = Arc::clone(&self.meanwhile);
        let git = move |folder: &Path, arguments: &[&str]| {
            let git = Command::new("git")
                .args(arguments)
                .current_dir(folder)
                .envs(variables)
                .output();
            git.unwrap().status.success()
        };
        match trouble {
            Trouble::Closes => Fault::Close,
            Trouble::Fails => Fault::Fail,
            Trouble::LosesAnswer => Fault::LoseAnswer,
            Trouble::Writes(name) => Fault::Meanwhile(Box::new(move || {
                add_line(&folder.join(name), "MINE-MEANWHILE");
                let mut meanwhile = meanwhile.lock().unwrap();
                meanwhile.words.insert("MINE-MEANWHILE".to_owned());
            })),
            Trouble::Stages => Fault::Meanwhile(Box::new(move || {
                add_line(&folder.join("later.txt"), "MINE-LATER");
                git(&folder, &["add", "later.txt"]);
                let mut meanwhile = meanwhile.lock().unwrap();
                meanwhile.words.insert("MINE-LATER".to_owned());
            })),
            Trouble::Commits => Fault::Meanwhile(Box::new(move || {
                let commit = [
                    "commit",
                    "--quiet",
                    "--allow-empty",
                    "--message",
                    "Terminal",
                ];
                meanwhile.lock().unwrap().has_committed = git(&folder, &commit);
            })),
            #[cfg(windows)]
            Trouble::Holds(name) => Fault::Meanwhile(Box::new(move || {
                meanwhile.lock().unwrap().held = hold(&folder.join(name));
            })),
        }
    }

    /// Talea ha detto che dei commit non sono più in nessun branch, e Annulla ci torna.
    pub fn is_told_about_commits(&self, answer: &Value) {
        if answer["strayCommits"].as_u64() > Some(0) {
            self.meanwhile.lock().unwrap().has_committed = false;
        }
    }

    /// Gli altri programmi hanno finito.
    pub fn is_over(&mut self) {
        let mut meanwhile = self.meanwhile.lock().unwrap();
        meanwhile.held = None;
        self.words.append(&mut meanwhile.words);
    }

    /// Ciò che non si trova più.
    pub fn lost(&self, bench: &Bench) -> Option<String> {
        let words = missing_words(bench, &self.words);
        if !words.is_empty() {
            return Some(format!("{words:?} are LOST"));
        }
        // In un rebase fermo può essere fra i commit ancora da riapplicare.
        let is_rebasing = self.folder.join(".git/rebase-merge").exists();
        let has_committed = self.meanwhile.lock().unwrap().has_committed && !is_rebasing;
        let subjects = bench.subjects();
        (has_committed && !subjects.contains("Terminal"))
            .then(|| format!("the commit of the terminal is LOST: {subjects}"))
    }
}

fn add_line(file: &Path, line: &str) {
    let mut options = OpenOptions::new();
    let mut file = options.create(true).append(true).open(file).unwrap();
    writeln!(file, "{line}").unwrap();
}

/// Come fanno molti editor: si può leggere e scrivere, ma non eliminare o sostituire. Niente se il file non c'è.
#[cfg(windows)]
fn hold(file: &Path) -> Option<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ_AND_WRITE: u32 = 3;
    let mut options = OpenOptions::new();
    let options = options.read(true).share_mode(SHARE_READ_AND_WRITE);
    options.open(file).ok()
}
