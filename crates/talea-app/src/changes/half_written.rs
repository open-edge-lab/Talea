//! File che un comando ha scritto prima di fermarsi. Vanno rimessi com'erano senza toccare ciò che nello stesso
//! momento ha scritto l'utente: un hook può lavorare per minuti, e intanto nell'editor si continua.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, FileChange, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Arrival, Stamps, find_obstructed, find_overwritten, is_stage_of_git, is_work_file,
    known_contents, moved_from, read_arriving, read_status, remove_files, restore_from_stage,
    written_from,
};

use super::ChangeTurn;
use super::local_work::parse_all;

/// Ciò che un comando non riuscito ha lasciato in stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftStage {
    /// Com'era. Git lo riscrive dopo tutti i file: si è fermato prima, ma alcuni può averli già scritti.
    Untouched,
    /// Tutto ciò che ha scritto il comando, e nient'altro.
    OfCommand,
    /// Ciò che ha scritto il comando, e anche ciò che ci ha messo qualcun altro.
    Shared,
}

impl LeftStage {
    /// Da leggere prima di rimettere a posto lo stage.
    pub async fn read(turn: &ChangeTurn, before: &WorkTreeStatus, failed: &WorkTreeStatus) -> Self {
        if failed.staged == before.staged && failed.head == before.head {
            return Self::Untouched;
        }
        match is_stage_of_git(turn.git(), turn.layout()).await {
            Ok(true) => Self::OfCommand,
            // Se non si sa, per esempio perché ci sono dei conflitti, si guarda un file alla volta.
            Ok(false) | Err(_) => Self::Shared,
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
}

impl HalfWritten<'_> {
    /// Rimette i file com'erano, quando lo stage lo è già: ogni differenza che prima non c'era dipende allora
    /// dai file.
    pub async fn put_files_back(self) -> Result<(), OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        let now = read_status(git.reader(), layout).await?;
        let changed = &names_of(&now.unstaged) - &names_of(&self.before.unstaged);
        let mut new = &new_in(&now) - &new_in(self.before);
        // Quelli uguali allo stage lasciato dal comando.
        let mut edited = &names_of(&self.failed.unstaged) | &new_in(self.failed);
        edited.extend(self.failed.conflicted.iter().map(|file| file.path.as_str()));
        let left = &(&changed | &new) - &edited;
        // Uno ignorato lo stato non lo elenca.
        let hidden = find_overwritten(git.reader(), layout, self.arrivals).await?;
        new.extend(hidden.iter().map(String::as_str));
        let all = &changed | &new;
        let seen = parse_all(all.iter().copied())?;
        let seen = Stamps::of(layout, &seen);
        let arriving = read_arriving(git.reader(), layout, self.arrivals).await;
        let arriving = arriving.unwrap_or_default();
        let nothing = BTreeSet::new();
        let (certain, suspects) = match self.stage {
            LeftStage::Untouched => (&nothing, &all),
            LeftStage::OfCommand => (&left, &nothing),
            LeftStage::Shared => (&nothing, &left),
        };
        // Può averli salvati anche negli ultimi istanti: allora git non li conosce.
        let certain_files = parse_all(certain.iter().copied())?;
        let (present, missing): (Vec<_>, Vec<_>) = certain_files
            .into_iter()
            .partition(|path| is_work_file(layout, path));
        let mut written = missing;
        written.extend(known_contents(git, layout, present).await?);
        let others = parse_all(all.difference(certain).copied())?;
        let (known, unknown) = recognise(self.turn, others, &self.versions()).await?;
        written.extend(known);
        let unknown = unknown.into_iter();
        let unknown = unknown.filter(|path| suspects.contains(path.as_str()));
        let unknown = unknown.collect();
        written.extend(self.written_among(unknown, &new, &arriving).await?);
        written.retain(|path| seen.is_current(layout, path));
        let (brought, rewritten): (Vec<_>, Vec<_>) = written
            .into_iter()
            .partition(|path| new.contains(path.as_str()));
        remove_files(layout, &brought)?;
        // Git toglie un file prima di riscriverlo. Gli altri che mancano li ha eliminati l'utente.
        let missing = parse_all(changed)?.into_iter();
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

    /// Commit da cui arrivano i file.
    fn versions(self) -> Vec<String> {
        self.arrivals.iter().filter_map(Arrival::commit).collect()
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
