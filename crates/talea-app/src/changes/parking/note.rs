//! Appunti fra i dati di git: quali stash contengono delle modifiche che Talea deve rimettere a posto.
//!
//! Restano lì finché non sono tornate. Così si ritrovano anche se nel frattempo Talea è stata chiusa, o se
//! l'operazione è stata conclusa da un altro programma. Di solito non ce n'è nessuno; più di uno se l'utente
//! continua a lavorare senza decidere che cosa fare dei primi.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Serialize;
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
pub struct Reason {
    operation: String,
    /// Vero se, dove le modifiche si scontrano con ciò che è arrivato, l'utente sceglie subito. Altrimenti restano
    /// nello stash.
    lets_choose: bool,
}

/// Come lo si scrive nell'appunto, dopo l'operazione.
const LETS_CHOOSE: &str = " choosing";

const CHOICES: &str = "choices";

impl Reason {
    fn of_operation(operation: impl Into<String>) -> Self {
        Self {
            operation: operation.into(),
            lets_choose: false,
        }
    }

    /// Per le operazioni che finiscono subito.
    pub fn moving() -> Self {
        Self::of_operation("moving")
    }

    /// Per ciò che aspetta mentre si abbandona un'operazione in pausa.
    pub fn abandoning() -> Self {
        Self::of_operation("abandon")
    }

    /// Per ciò che lascia il posto alle modifiche di prima. `has_choices` è vero se c'è anche quello che l'utente ha
    /// scritto per risolvere dei conflitti.
    pub fn undoing(has_choices: bool) -> Self {
        if has_choices {
            Self::of_operation(CHOICES)
        } else {
            Self::moving()
        }
    }

    /// Come compaiono nell'elenco degli stash le modifiche che ci restano.
    pub fn title(&self) -> &'static str {
        if self.operation == CHOICES {
            "Talea: what you wrote to solve the conflicts"
        } else {
            "Talea: local changes put aside"
        }
    }

    pub fn merging(commit: CommitId) -> Self {
        Self::of_operation(format!("merge {commit}"))
    }

    pub fn rebasing(onto: CommitId) -> Self {
        Self::of_operation(format!("rebase {onto}"))
    }

    pub fn copying(commit: CommitId) -> Self {
        Self::of_operation(format!("cherry-pick {commit}"))
    }

    pub fn reverting(commit: CommitId) -> Self {
        Self::of_operation(format!("revert {commit}"))
    }

    /// Lo stesso, ma se le modifiche si scontrano con ciò che è arrivato l'utente sceglie subito.
    #[must_use]
    pub fn letting_choose(self) -> Self {
        Self {
            lets_choose: true,
            ..self
        }
    }

    pub fn lets_choose(&self) -> bool {
        self.lets_choose
    }

    /// Vero se è la stessa operazione.
    pub fn is_same(&self, other: &Self) -> bool {
        self.operation == other.operation
    }

    fn parse(text: &str) -> Self {
        let operation = text.strip_suffix(LETS_CHOOSE);
        Self {
            operation: operation.unwrap_or(text).to_owned(),
            lets_choose: operation.is_some(),
        }
    }

    fn describe(&self) -> String {
        let end = if self.lets_choose { LETS_CHOOSE } else { "" };
        format!("{}{end}", self.operation)
    }

    /// Niente per un'operazione che Talea non può aver cominciato.
    pub fn of(paused: &PausedOperation) -> Option<Self> {
        match paused {
            PausedOperation::Merge { commit, .. } => Some(Self::merging(*commit)),
            PausedOperation::Rebase { onto, .. } => Some(Self::rebasing(*onto)),
            PausedOperation::CherryPick { commit, .. } => commit.map(Self::copying),
            PausedOperation::Revert { commit, .. } => commit.map(Self::reverting),
            PausedOperation::ApplyPatches { .. } | PausedOperation::WorkReturn { .. } => None,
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
        notes.rfind(|note| note.reason.is_same(reason))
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
            reason: Reason::parse(reason),
        })
    });
    notes.collect()
}

/// Sostituisce il file tutto in una volta, senza scriverci dentro: potrebbe essere un collegamento a un file
/// che non c'entra.
fn write_all(layout: &RepositoryLayout, notes: &[Note]) -> io::Result<()> {
    #[cfg(test)]
    talea_git::faults::before_writing()?;
    let mut file = NamedTempFile::new_in(layout.git_dir())?;
    for Note { stash, reason } in notes {
        writeln!(file, "{stash} {}", reason.describe())?;
    }
    file.persist(place(layout))?;
    Ok(())
}

/// Stash con delle modifiche che Talea ha messo da parte. Di ogni tipo il più recente.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaitingStashes {
    /// Torneranno da sole, alla fine dell'operazione in pausa.
    pub returning: Option<CommitId>,
    /// Non le rimetterà a posto nessuno: l'operazione che aspettavano non è più in pausa. Si riprendono con
    /// `stash.pop`.
    pub left_behind: Option<CommitId>,
}

pub async fn read_waiting_stashes(
    git: &Git,
    layout: &RepositoryLayout,
) -> Result<WaitingStashes, GitError> {
    let mut notes = read_all(layout);
    // Quasi sempre non ce ne sono, e basta guardare un file.
    if notes.is_empty() {
        return Ok(WaitingStashes::default());
    }
    let (paused, stashes) = tokio::try_join!(read_paused(git, layout), list_stashes(git, layout))?;
    notes.retain(|note| stashes.contains(&note.stash));
    let paused = paused.as_ref().and_then(Reason::of);
    let is_waiting = |note: &Note| paused.as_ref().is_some_and(|it| it.is_same(&note.reason));
    let (returning, left): (Vec<_>, Vec<_>) = notes.into_iter().partition(is_waiting);
    let latest = |notes: Vec<Note>| notes.last().map(|note| note.stash);
    Ok(WaitingStashes {
        returning: latest(returning),
        left_behind: latest(left),
    })
}

/// Vero se uno stash aspetta ancora di tornare al suo posto.
pub fn is_left_behind(layout: &RepositoryLayout, stash: CommitId) -> bool {
    read_all(layout).iter().any(|note| note.stash == stash)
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
