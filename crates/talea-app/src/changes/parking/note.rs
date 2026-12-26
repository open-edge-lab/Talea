//! Appunti fra i dati di git: quali stash contengono delle modifiche che Talea deve rimettere a posto.
//!
//! Restano lì finché non sono tornate. Così si ritrovano anche se nel frattempo Talea è stata chiusa, o se
//! l'operazione è stata conclusa da un altro programma. Di solito non ce n'è nessuno; più di uno se l'utente
//! continua a lavorare senza decidere che cosa fare dei primi.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use talea_core::{CommitId, PausedOperation, RepositoryLayout};
use talea_git::{Git, GitError, list_stashes, read_paused};
use tempfile::NamedTempFile;

const NAME: &str = "talea-waiting-stashes";

/// Più di così non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 16 * 1024;

/// Di quelli più vecchi l'utente avrà ormai deciso, magari eliminando gli stash dal terminale.
const MOST_NOTES: usize = 50;

/// Operazione per cui le modifiche sono da parte. Si riconosce da ciò che unisce o riapplica, che non
/// cambia mentre è in pausa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason(String);

impl Reason {
    /// Per le operazioni che finiscono subito.
    pub fn moving() -> Self {
        Self("moving".to_owned())
    }

    /// Per ciò che aspetta mentre si abbandona un'operazione in pausa.
    pub fn abandoning() -> Self {
        Self("abandon".to_owned())
    }

    pub fn merging(commit: CommitId) -> Self {
        Self(format!("merge {commit}"))
    }

    pub fn rebasing(onto: CommitId) -> Self {
        Self(format!("rebase {onto}"))
    }

    pub fn copying(commit: CommitId) -> Self {
        Self(format!("cherry-pick {commit}"))
    }

    pub fn reverting(commit: CommitId) -> Self {
        Self(format!("revert {commit}"))
    }

    /// Niente per un'operazione che Talea non può aver cominciato.
    pub fn of(paused: &PausedOperation) -> Option<Self> {
        match paused {
            PausedOperation::Merge { commit, .. } => Some(Self::merging(*commit)),
            PausedOperation::Rebase { onto, .. } => Some(Self::rebasing(*onto)),
            PausedOperation::CherryPick { commit, .. } => commit.map(Self::copying),
            PausedOperation::Revert { commit, .. } => commit.map(Self::reverting),
            PausedOperation::ApplyPatches { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub stash: CommitId,
    pub reason: Reason,
}

impl Note {
    /// Quello di un'operazione, il più recente.
    pub fn find(layout: &RepositoryLayout, reason: &Reason) -> Option<Self> {
        let mut notes = read_all(layout).into_iter();
        notes.rfind(|note| note.reason == *reason)
    }

    pub fn write(&self, layout: &RepositoryLayout) -> io::Result<()> {
        let mut notes = read_all(layout);
        notes.push(self.clone());
        let oldest = notes.len().saturating_sub(MOST_NOTES);
        write_all(layout, &notes[oldest..])
    }

    pub fn remove(&self, layout: &RepositoryLayout) {
        forget_left_behind(layout, self.stash);
    }
}

/// Dal più vecchio. Manca ciò che non è scritto come lo scrive Talea.
fn read_all(layout: &RepositoryLayout) -> Vec<Note> {
    let mut text = String::new();
    let Ok(file) = File::open(place(layout)) else {
        return Vec::new();
    };
    if file.take(LONGEST_BYTES).read_to_string(&mut text).is_err() {
        return Vec::new();
    }
    let notes = text.lines().filter_map(|line| {
        let (stash, reason) = line.split_once(' ')?;
        Some(Note {
            stash: CommitId::parse(stash)?,
            reason: Reason(reason.to_owned()),
        })
    });
    notes.collect()
}

/// Sostituisce il file tutto in una volta, senza scriverci dentro: potrebbe essere un collegamento a un file
/// che non c'entra.
fn write_all(layout: &RepositoryLayout, notes: &[Note]) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(layout.git_dir())?;
    for Note { stash, reason } in notes {
        writeln!(file, "{stash} {}", reason.0)?;
    }
    file.persist(place(layout))?;
    Ok(())
}

/// Stash con delle modifiche che nessuno rimetterà a posto da solo: l'operazione che aspettavano non è più
/// in pausa. Se sono più di uno, il più recente.
pub async fn read_left_behind(
    git: &Git,
    layout: &RepositoryLayout,
) -> Result<Option<CommitId>, GitError> {
    let mut notes = read_all(layout);
    // Quasi sempre non ce ne sono, e basta guardare un file.
    if notes.is_empty() {
        return Ok(None);
    }
    let paused = read_paused(git, layout).await?;
    let paused = paused.as_ref().and_then(Reason::of);
    notes.retain(|note| paused.as_ref() != Some(&note.reason));
    let stashes = list_stashes(git, layout).await?;
    let known = notes.into_iter().map(|note| note.stash);
    Ok(known.rev().find(|stash| stashes.contains(stash)))
}

/// Dimentica che uno stash aspettava di tornare al suo posto.
pub fn forget_left_behind(layout: &RepositoryLayout, stash: CommitId) {
    let mut notes = read_all(layout);
    let count = notes.len();
    notes.retain(|note| note.stash != stash);
    if notes.len() == count {
        return;
    }
    let forgotten = if notes.is_empty() {
        std::fs::remove_file(place(layout))
    } else {
        write_all(layout, &notes)
    };
    if let Err(error) = forgotten {
        tracing::warn!(%error, "the note about a waiting stash was not removed");
    }
}

fn place(layout: &RepositoryLayout) -> PathBuf {
    layout.git_dir().join(NAME)
}
