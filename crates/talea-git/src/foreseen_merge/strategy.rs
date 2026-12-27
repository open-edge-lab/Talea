//! La strategia con cui `git merge` scrive un risultato già calcolato.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;
use tempfile::TempDir;

use super::ForeseenMerge;
use super::program_folder::{create_folder_in, write_program};
use crate::error::GitError;
use crate::process::Companion;
use crate::runner::{Answer, GIVEN_UP, Git, index_lock};
use crate::work_file;

/// Come si chiama. Git la cerca fra i programmi, con `git-merge-` davanti.
pub(crate) const STRATEGY: &str = "talea";

const SCRIPT: &str = include_str!("strategy.sh");

/// File con cui lo script racconta a che punto è: partito, con la prenotazione dello stage, scritto tutto, finito.
const STARTED: &str = "started";
const LOCKED: &str = "locked";
const APPLIED: &str = "applied";
const ENDED: &str = "ended";

/// Ciò che dice se il commit corrente non è più quello con cui è stata calcolata l'unione.
const MOVED: &str = "error: the current commit is no longer the one the merge was worked out for";

impl ForeseenMerge {
    /// Prepara la strategia con cui consegnare a git il risultato.
    pub(crate) fn as_strategy(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
    ) -> Result<Strategy, GitError> {
        let merged = &self.merged;
        let prepared = create_folder_in(&self.place).and_then(|folder| {
            let place = folder.path();
            let nothing = "0".repeat(merged.tree.to_string().len());
            fs::write(place.join("messages"), &merged.messages)?;
            fs::write(place.join("conflicts"), merged.conflicts.as_stage(&nothing))?;
            if self.is_sparse {
                fs::write(place.join("outside"), merged.conflicts.as_list())?;
            }
            write_program(&place.join(format!("git-merge-{STRATEGY}")), SCRIPT)?;
            Ok(folder)
        });
        let folder = prepared.map_err(|error| GitError::file(&self.place, error))?;
        let stage = repository.git_dir().join("index");
        let conflicts = if merged.is_clean { "none" } else { "some" };
        let variables = [
            ("TALEA_MERGE", as_seen_by_sh(folder.path().to_owned())),
            ("TALEA_HEAD", self.head.to_string().into()),
            ("TALEA_TREE", merged.tree.to_string().into()),
            ("TALEA_INDEX", as_seen_by_sh(stage)),
            ("TALEA_CONFLICTS", conflicts.into()),
            ("TALEA_NOWHERE", git.nowhere().to_owned()),
            ("TALEA_MOVED", MOVED.into()),
            ("TALEA_GIVEN_UP", GIVEN_UP.into()),
        ];
        Ok(Strategy {
            place: folder.path().to_owned(),
            folder: Some(folder),
            lock: index_lock(repository),
            variables,
        })
    }
}

/// Su Windows `sh` conosce anche i percorsi del sistema, ma la barra rovesciata per lui ha un altro significato.
#[cfg(windows)]
fn as_seen_by_sh(place: PathBuf) -> OsString {
    let place = place.into_os_string().into_string();
    place.map_or_else(|place| place, |place| place.replace('\\', "/").into())
}

#[cfg(unix)]
fn as_seen_by_sh(place: PathBuf) -> OsString {
    place.into_os_string()
}

/// Com'è finito lo script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ending {
    /// Git non lo ha avviato.
    Unused,
    /// Non ha mai avuto la prenotazione dello stage, e non ha toccato nulla.
    Excluded,
    /// Lo stage non contiene il risultato. I file, se lo script si è fermato a metà, sì.
    GivenUp,
    /// Stage e file contengono il risultato. Il codice di uscita non basta a dirlo: può essere lo stesso di chi non ha
    /// nemmeno cominciato.
    Applied,
}

/// Cartella con il programma che applica un'unione già calcolata. Se Talea si chiude prima che abbia finito la cartella
/// resta: gli serve ancora.
#[derive(Debug)]
pub(crate) struct Strategy {
    place: PathBuf,
    /// Manca quando non serve più.
    folder: Option<TempDir>,
    /// Prenotazione dello stage, che lo script lascia dov'è se rinuncia.
    lock: PathBuf,
    variables: [(&'static str, OsString); 8],
}

impl Strategy {
    pub fn folder(&self) -> &Path {
        &self.place
    }

    pub fn variables(&self) -> &[(&'static str, OsString)] {
        &self.variables
    }

    /// Da chiamare quando il comando è finito, e lo script con lui. Toglie la prenotazione, se ha rinunciato.
    pub fn close(mut self) -> Ending {
        let ending = if self.has_said(APPLIED) {
            Ending::Applied
        } else if self.has_said(LOCKED) {
            Ending::GivenUp
        } else if self.has_said(STARTED) {
            Ending::Excluded
        } else {
            Ending::Unused
        };
        if ending == Ending::GivenUp
            && let Err(error) = work_file::remove(&self.lock)
        {
            tracing::warn!(%error, "the lock of a merge that was given up was not removed");
        }
        // Senza la sua cartella, uno script che parta soltanto adesso non fa più nulla.
        drop(self.folder.take());
        ending
    }

    fn has_said(&self, name: &str) -> bool {
        self.place.join(name).exists()
    }
}

impl Companion for Strategy {
    fn is_over(&self) -> bool {
        self.has_said(ENDED) || !self.has_said(STARTED)
    }
}

impl Drop for Strategy {
    fn drop(&mut self) {
        if let Some(folder) = self.folder.take() {
            let folder = folder.keep();
            tracing::debug!(folder = %folder.display(), "a merge goes on by itself");
        }
    }
}

/// Vero se lo script ha trovato un altro commit corrente: il risultato non vale più.
pub(crate) fn has_moved(answer: &Answer) -> bool {
    answer.stderr.contains(MOVED)
}

/// Solo ciò che spiega perché lo script ha rinunciato. Quello che segue è git, che non riesce a tornare indietro, e i
/// messaggi sono di un'unione che non c'è stata.
pub(crate) fn reason_only(mut answer: Answer) -> Answer {
    answer.stdout.clear();
    if let Some((reason, _)) = answer.stderr.split_once(GIVEN_UP) {
        answer.stderr = reason.trim_end().to_owned();
    }
    answer
}
