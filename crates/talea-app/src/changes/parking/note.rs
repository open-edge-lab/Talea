//! Appunto fra i dati di git: quale stash contiene delle modifiche che Talea deve rimettere a posto.
//!
//! Resta lì finché non sono tornate. Così si ritrovano anche se nel frattempo Talea è stata chiusa, o se
//! l'operazione è stata conclusa da un altro programma.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use talea_core::{CommitId, PausedOperation, RepositoryLayout};
use talea_git::{Git, GitError, list_stashes, read_paused};
use tempfile::NamedTempFile;

const NAME: &str = "talea-waiting-stash";

/// Più di così non lo ha scritto Talea.
const LONGEST_BYTES: u64 = 1024;

/// Operazione per cui le modifiche sono da parte. Si riconosce da ciò che unisce o riapplica, che non
/// cambia mentre è in pausa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason(String);

impl Reason {
    /// Per le operazioni che finiscono subito.
    pub fn moving() -> Self {
        Self("moving".to_owned())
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
    /// Niente se manca, o se non è scritto come lo scrive Talea.
    pub fn read(layout: &RepositoryLayout) -> Option<Self> {
        let mut text = String::new();
        let file = File::open(place(layout)).ok()?;
        file.take(LONGEST_BYTES).read_to_string(&mut text).ok()?;
        let mut lines = text.lines();
        let stash = CommitId::parse(lines.next()?)?;
        let reason = Reason(lines.next()?.to_owned());
        Some(Self { stash, reason })
    }

    /// Sostituisce il file tutto in una volta, senza scriverci dentro: potrebbe essere un collegamento a un
    /// file che non c'entra.
    pub fn write(&self, layout: &RepositoryLayout) -> io::Result<()> {
        let mut file = NamedTempFile::new_in(layout.git_dir())?;
        writeln!(file, "{}\n{}", self.stash, self.reason.0)?;
        file.persist(place(layout))?;
        Ok(())
    }

    pub fn remove(&self, layout: &RepositoryLayout) {
        // Nel frattempo può averne preso il posto un altro.
        if Self::read(layout).as_ref() == Some(self)
            && let Err(error) = std::fs::remove_file(place(layout))
        {
            tracing::warn!(%error, "the note about a waiting stash was not removed");
        }
    }
}

/// Stash con delle modifiche che nessuno rimetterà a posto da solo: l'operazione che aspettavano non è più
/// in pausa.
pub async fn read_left_behind(
    git: &Git,
    layout: &RepositoryLayout,
) -> Result<Option<CommitId>, GitError> {
    // Quasi sempre non c'è, e basta guardare un file.
    let Some(note) = Note::read(layout) else {
        return Ok(None);
    };
    let paused = read_paused(git, layout).await?;
    if paused.and_then(|paused| Reason::of(&paused)) == Some(note.reason) {
        return Ok(None);
    }
    let stashes = list_stashes(git, layout).await?;
    Ok(stashes.contains(&note.stash).then_some(note.stash))
}

/// Dimentica che uno stash aspettava di tornare al suo posto.
pub fn forget_left_behind(layout: &RepositoryLayout, stash: CommitId) {
    if let Some(note) = Note::read(layout).filter(|note| note.stash == stash) {
        note.remove(layout);
    }
}

fn place(layout: &RepositoryLayout) -> PathBuf {
    layout.git_dir().join(NAME)
}
