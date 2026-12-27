//! La strategia con cui `git merge` scrive un risultato già calcolato.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use talea_core::RepositoryLayout;
use tempfile::TempDir;

use super::ForeseenMerge;
use super::program_folder::{create_folder_in, write_program};
use crate::error::GitError;
use crate::runner::{Answer, GIVEN_UP, index_lock};
use crate::work_file;

/// Come si chiama. Git la cerca fra i programmi, con `git-merge-` davanti.
pub(crate) const STRATEGY: &str = "talea";

const SCRIPT: &str = include_str!("strategy.sh");

/// File con cui lo script dice di avere la prenotazione dello stage, e poi di aver scritto tutto.
const LOCKED: &str = "locked";
const APPLIED: &str = "applied";

/// Ciò che dice se il commit corrente non è più quello con cui è stata calcolata l'unione.
const MOVED: &str = "error: the current commit is no longer the one the merge was worked out for";

impl ForeseenMerge {
    /// Prepara la strategia con cui consegnare a git il risultato.
    pub(crate) fn as_strategy(&self, repository: &RepositoryLayout) -> Result<Strategy, GitError> {
        let merged = &self.merged;
        let prepared = create_folder_in(&self.place).and_then(|folder| {
            let place = folder.path();
            let nothing = "0".repeat(merged.tree.to_string().len());
            fs::write(place.join("messages"), &merged.messages)?;
            fs::write(place.join("conflicts"), merged.conflicts.as_stage(&nothing))?;
            if self.is_sparse {
                fs::write(place.join("outside"), merged.conflicts.as_list())?;
            }
            if merged.is_clean {
                fs::write(place.join("clean"), "")?;
            }
            write_program(&place.join(format!("git-merge-{STRATEGY}")), SCRIPT)?;
            Ok(folder)
        });
        let folder = prepared.map_err(|error| GitError::file(&self.place, error))?;
        let stage = repository.git_dir().join("index");
        let variables = [
            ("TALEA_MERGE", as_seen_by_sh(folder.path().to_owned())),
            ("TALEA_HEAD", self.head.to_string().into()),
            ("TALEA_TREE", merged.tree.to_string().into()),
            ("TALEA_INDEX", as_seen_by_sh(stage)),
            ("TALEA_MOVED", MOVED.into()),
            ("TALEA_GIVEN_UP", GIVEN_UP.into()),
        ];
        Ok(Strategy {
            folder,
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

/// Cartella con il programma che applica un'unione già calcolata. Sparisce con questo valore.
#[derive(Debug)]
pub(crate) struct Strategy {
    folder: TempDir,
    /// Prenotazione dello stage, che lo script lascia dov'è se rinuncia.
    lock: PathBuf,
    variables: [(&'static str, OsString); 6],
}

impl Strategy {
    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub fn variables(&self) -> &[(&'static str, OsString)] {
        &self.variables
    }

    /// Vero se stage e file contengono il risultato. Il codice di uscita non lo dice: è lo stesso di un conflitto.
    pub fn is_applied(&self) -> bool {
        self.has_said(APPLIED)
    }

    /// Toglie la prenotazione, se lo script ha rinunciato. Il comando deve essere finito.
    pub fn release(&self) {
        if self.has_said(LOCKED)
            && !self.is_applied()
            && let Err(error) = work_file::remove(&self.lock)
        {
            tracing::warn!(%error, "the lock of a merge that was given up was not removed");
        }
    }

    fn has_said(&self, name: &str) -> bool {
        self.folder().join(name).exists()
    }
}

/// Vero se lo script ha trovato un altro commit corrente: il risultato non vale più.
pub(crate) fn has_moved(answer: &Answer) -> bool {
    answer.stderr.contains(MOVED)
}

/// Solo ciò che spiega perché lo script ha rinunciato. Quello che segue è git, che non riesce a tornare indietro.
pub(crate) fn reason_only(mut answer: Answer) -> Answer {
    if let Some((reason, _)) = answer.stderr.split_once(GIVEN_UP) {
        answer.stderr = reason.trim_end().to_owned();
    }
    answer
}
