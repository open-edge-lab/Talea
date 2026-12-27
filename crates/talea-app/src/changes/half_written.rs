//! File che un comando ha scritto prima di fermarsi. Vanno rimessi com'erano senza toccare ciò che nello stesso
//! momento ha scritto l'utente: un hook può lavorare per minuti, e intanto nell'editor si continua.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, FileChange, Head, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Arrival, Stamps, find_obstructed, find_overwritten, is_work_file, known_contents, moved_from,
    read_arriving, read_status, remove_files, restore_from_stage, written_from,
};

use super::ChangeTurn;
use super::local_work::parse_all;

/// Ciò che un comando non riuscito ha lasciato in stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftStage {
    /// Com'era. Git lo riscrive dopo tutti i file: si è fermato prima, ma alcuni può averli già scritti.
    Untouched,
    /// Un altro: ciò che ha scritto il comando e, forse, ciò che ci ha messo qualcun altro.
    Changed,
}

impl LeftStage {
    pub fn compare(before: &WorkTreeStatus, failed: &WorkTreeStatus) -> Self {
        if failed.staged == before.staged && failed.head == before.head {
            Self::Untouched
        } else {
            Self::Changed
        }
    }
}

/// Un comando che non è riuscito dopo aver già riscritto qualcosa.
#[derive(Debug, Clone, Copy)]
pub struct HalfWritten<'a> {
    pub turn: &'a ChangeTurn,
    /// Prima di cominciare.
    pub before: &'a WorkTreeStatus,
    /// Appena si è fermato.
    pub failed: &'a WorkTreeStatus,
    pub stage: LeftStage,
    pub arrivals: &'a [Arrival],
    /// Risultato dell'ultima unione di due versioni, se git se lo ricorda.
    pub merged: Option<&'a str>,
    /// Vero se si torna a un commit diverso da quello di prima, creato da qualcun altro nel frattempo.
    pub is_elsewhere: bool,
}

impl HalfWritten<'_> {
    /// Rimette i file com'erano, quando lo stage lo è già: ogni differenza che prima non c'era dipende allora
    /// dai file.
    ///
    /// Chi ha scritto un file lo dicono il suo nome e il suo contenuto. Che sia uguale a quello in stage non basta: può
    /// avercelo messo l'utente, per un commit che è stato rifiutato anche lui.
    pub async fn put_files_back(self) -> Result<(), OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        let now = read_status(git.reader(), layout).await?;
        let known = names_of(&self.before.unstaged);
        let mut changed = names_of(&now.unstaged);
        if !self.is_elsewhere {
            changed = &changed - &known;
        }
        let mut new = &new_in(&now) - &new_in(self.before);
        // Quelli uguali allo stage lasciato dal comando.
        let mut edited = &names_of(&self.failed.unstaged) | &new_in(self.failed);
        edited.extend(self.failed.conflicted.iter().map(|file| file.path.as_str()));
        let left = &(&changed | &new) - &edited;
        // Uno ignorato lo stato non lo elenca.
        let hidden = find_overwritten(git.reader(), layout, self.arrivals).await?;
        new.extend(hidden.iter().map(String::as_str));
        let all = &changed | &new;
        let files = parse_all(all.iter().copied())?;
        let seen = Stamps::of(layout, &files);
        let arriving = read_arriving(git.reader(), layout, self.arrivals).await;
        let arriving = arriving.unwrap_or_default();
        let (mut written, unknown) = recognise(self.turn, files, &self.versions()).await?;
        let suspects = match self.stage {
            LeftStage::Untouched => &all,
            LeftStage::Changed => &left,
        };
        let unknown = unknown.into_iter().filter(|path| {
            let name = path.as_str();
            suspects.contains(name) && !known.contains(name)
        });
        let unknown = unknown.collect();
        written.extend(self.written_among(unknown, &new, &arriving).await?);
        written.retain(|path| seen.is_current(layout, path));
        let (brought, rewritten): (Vec<_>, Vec<_>) = written
            .into_iter()
            .partition(|path| new.contains(path.as_str()));
        remove_files(layout, &brought)?;
        // Git toglie un file prima di riscriverlo. Gli altri che mancano li ha eliminati l'utente.
        let missing = parse_all(&changed - &known)?.into_iter();
        let missing =
            missing.filter(|path| arriving.contains(path.as_str()) && !is_work_file(layout, path));
        put_back(self.turn, rewritten.into_iter().chain(missing)).await
    }

    /// Fra i file che non contengono ciò che registra uno dei commit in arrivo, quelli che può comunque aver
    /// scritto il comando: li ha portati in una cartella rinominata, o contengono due versioni unite.
    async fn written_among(
        self,
        mut unknown: Vec<RepositoryPath>,
        new: &BTreeSet<&str>,
        arriving: &BTreeSet<String>,
    ) -> Result<Vec<RepositoryPath>, OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        let mut written = Vec::new();
        for commit in self.versions() {
            let new = unknown.iter().filter(|path| new.contains(path.as_str()));
            let moved = moved_from(git, layout, &commit, new.cloned().collect()).await?;
            unknown.retain(|path| !moved.contains(path));
            written.extend(moved);
        }
        if self.is_result_known() {
            // Ogni versione che il comando può aver scritto è già stata riconosciuta: questi sono dell'utente.
            return Ok(written);
        }
        unknown.retain(|path| arriving.contains(path.as_str()));
        let merged = known_contents(git, layout, unknown).await?;
        // Nel cestino: il loro contenuto non è altrove, e potrebbe averlo messo in stage l'utente.
        let root = layout.root();
        let files: Vec<_> = merged.iter().map(|path| root.join(path.as_str())).collect();
        if !files.is_empty() {
            self.turn.trash().take(root, files).await?;
        }
        written.extend(merged);
        Ok(written)
    }

    /// Vero se si sa che cosa contengono i file in cui il comando ha unito due versioni. Se l'utente ha scelto una strategia
    /// sua, git può non ricordarlo.
    fn is_result_known(self) -> bool {
        let is_exact = |arrival: &Arrival| {
            matches!(
                arrival,
                Arrival::Whole { .. } | Arrival::Merged { .. } | Arrival::Files { .. }
            )
        };
        self.merged.is_some() || self.arrivals.iter().all(is_exact)
    }

    /// Commit e cartelle con ciò che può aver scritto il comando. Se ha già creato dei commit, i suoi file possono essere come
    /// in quello a cui è arrivato.
    fn versions(self) -> Vec<String> {
        let arrived = self.arrivals.iter().filter_map(Arrival::commit);
        let reached = [&self.failed.head].into_iter();
        let reached = reached.filter(|head| **head != self.before.head);
        let reached = reached.filter_map(Head::commit);
        arrived
            .chain(reached.map(|commit| commit.to_string()))
            .chain(self.merged.map(str::to_owned))
            .collect()
    }
}

/// Riporta alla versione in stage i file che contengono ciò che registra uno dei commit indicati, e quelli che
/// mancano. Gli altri restano come sono: può averli scritti l'utente.
pub async fn put_back_written(
    turn: &ChangeTurn,
    files: Vec<RepositoryPath>,
    versions: &[String],
) -> Result<(), OperationError> {
    let files = files.into_iter();
    let (present, missing): (Vec<_>, Vec<_>) =
        files.partition(|path| is_work_file(turn.layout(), path));
    let (written, _) = recognise(turn, present, versions).await?;
    put_back(turn, written.into_iter().chain(missing)).await
}

/// Divide i file fra quelli che contengono ciò che registra uno dei commit indicati, e gli altri.
async fn recognise(
    turn: &ChangeTurn,
    files: Vec<RepositoryPath>,
    versions: &[String],
) -> Result<(Vec<RepositoryPath>, Vec<RepositoryPath>), OperationError> {
    let (mut written, mut unknown) = (Vec::new(), files);
    for commit in versions {
        let known = written_from(turn.git(), turn.layout(), commit, unknown.clone()).await?;
        unknown.retain(|path| !known.contains(path));
        written.extend(known);
    }
    Ok((written, unknown))
}

async fn put_back(
    turn: &ChangeTurn,
    files: impl IntoIterator<Item = RepositoryPath>,
) -> Result<(), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    // Al posto di un file che manca può esserci una cartella, con altri file dentro.
    let files = files.into_iter();
    let files = files.filter(|path| find_obstructed(layout, [path]).is_none());
    if let Ok(files) = ChosenFiles::try_from(files.collect::<Vec<_>>()) {
        restore_from_stage(git, layout, &files).await?;
    }
    Ok(())
}

fn names_of(files: &[FileChange]) -> BTreeSet<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

/// Una cartella è un altro repository, e non riguarda questo.
fn new_in(status: &WorkTreeStatus) -> BTreeSet<&str> {
    let new = status.untracked.iter().map(String::as_str);
    new.filter(|name| !name.ends_with('/')).collect()
}
