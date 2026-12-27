//! La strategia con cui `git merge` scrive un risultato già calcolato.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;

use tempfile::TempDir;

use super::ForeseenMerge;
use crate::error::GitError;
use crate::object_id::ObjectId;

/// Come si chiama. Git la cerca fra i programmi, con `git-merge-` davanti.
pub(crate) const STRATEGY: &str = "talea";

const SCRIPT: &str = include_str!("strategy.sh");

/// File con cui lo script dice di aver scritto tutto.
const APPLIED: &str = "applied";

impl ForeseenMerge {
    /// Prepara la strategia con cui consegnare a git il risultato.
    pub(crate) fn as_strategy(&self) -> Result<Strategy, GitError> {
        let prepared = tempfile::Builder::new().prefix("talea-merge-").tempdir();
        let prepared = prepared.and_then(|folder| {
            let place = folder.path();
            let nothing = "0".repeat(self.tree.to_string().len());
            fs::write(place.join("messages"), &self.messages)?;
            fs::write(place.join("conflicts"), self.conflicts.as_input(&nothing))?;
            fs::write(place.join("unfinished"), self.unfinished.as_input(&nothing))?;
            write_program(&place.join(format!("git-merge-{STRATEGY}")))?;
            Ok(folder)
        });
        Ok(Strategy {
            folder: prepared.map_err(|error| GitError::file(Path::new("."), error))?,
            tree: self.tree,
        })
    }
}

#[cfg(windows)]
fn write_program(place: &Path) -> io::Result<()> {
    fs::write(place, SCRIPT)
}

#[cfg(unix)]
fn write_program(place: &Path) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = fs::File::options()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(place)?;
    file.write_all(SCRIPT.as_bytes())
}

/// Cartella con il programma che applica un'unione già calcolata. Sparisce con questo valore.
#[derive(Debug)]
pub(crate) struct Strategy {
    folder: TempDir,
    tree: ObjectId,
}

impl Strategy {
    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub fn variables(&self) -> [(&'static str, OsString); 2] {
        [
            ("TALEA_MERGE", self.folder().as_os_str().to_owned()),
            ("TALEA_TREE", self.tree.to_string().into()),
        ]
    }

    /// Vero se stage e file contengono il risultato. Il codice di uscita non lo dice: è lo stesso di un conflitto.
    pub fn is_applied(&self) -> bool {
        self.folder().join(APPLIED).exists()
    }
}
