//! File che un comando ha scritto prima di fermarsi. Vanno rimessi com'erano senza toccare ciò che nello stesso
//! momento ha scritto l'utente: un hook può lavorare per minuti, e intanto nell'editor si continua.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, FileChange, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Arrival, find_obstructed, find_overwritten, is_work_file, read_arriving, read_status,
    registered_in, remove_files, restore_from_stage, written_from,
};

use super::ChangeTurn;
use super::local_work::parse_all;

/// Un comando che non è riuscito dopo aver già riscritto qualcosa.
#[derive(Debug, Clone, Copy)]
pub struct HalfWritten<'a> {
    pub turn: &'a ChangeTurn,
    /// Prima di cominciare.
    pub before: &'a WorkTreeStatus,
    /// Appena si è fermato.
    pub failed: &'a WorkTreeStatus,
    pub arrivals: &'a [Arrival],
}

impl HalfWritten<'_> {
    /// Rimette i file com'erano, quando lo stage lo è già: ogni differenza che prima non c'era dipende allora
    /// dai file.
    pub async fn put_files_back(self) -> Result<(), OperationError> {
        let now = read_status(self.turn.git().reader(), self.turn.layout()).await?;
        self.put_changed_back(&now).await?;
        self.remove_new(&now).await
    }

    async fn put_changed_back(self, now: &WorkTreeStatus) -> Result<(), OperationError> {
        let changed = &names_of(&now.unstaged) - &names_of(&self.before.unstaged);
        let edited = names_of(&self.failed.unstaged);
        // Quelli che erano uguali allo stage lasciato dal comando li ha scritti lui.
        put_back(self.turn, parse_all(changed.difference(&edited).copied())?).await?;
        let edited = parse_all(changed.intersection(&edited).copied())?;
        let unknown = put_back_written(self.turn, edited, &self.versions()).await?;
        let merged = self.merged_among(unknown).await;
        self.throw_away(&merged).await?;
        put_back(self.turn, merged).await
    }

    /// Toglie i file nuovi che ha portato il comando.
    async fn remove_new(self, now: &WorkTreeStatus) -> Result<(), OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        let known: BTreeSet<_> = self.before.untracked.iter().collect();
        let mut new = find_overwritten(git.reader(), layout, self.arrivals).await?;
        new.extend(
            now.untracked
                .iter()
                .filter(|name| !known.contains(name))
                .cloned(),
        );
        let new: BTreeSet<_> = new.iter().map(String::as_str).collect();
        let written = &names_of(&self.failed.staged) - &names_of(&self.failed.unstaged);
        remove_files(layout, &parse_all(new.intersection(&written).copied())?)?;
        let mut unknown = parse_all(new.difference(&written).copied())?;
        for commit in self.versions() {
            // Anche con un altro nome: git può averli portati in una cartella rinominata.
            let expected = registered_in(git, layout, &commit, unknown.clone()).await?;
            remove_files(layout, &expected)?;
            unknown.retain(|path| !expected.contains(path));
        }
        let merged = self.merged_among(unknown).await;
        self.throw_away(&merged).await
    }

    /// File che di certo ha scritto il comando, anche se il loro contenuto non è in nessun commit perché
    /// unisce due versioni. Quando ha finito di scrivere i file riscrive lo stage: se lo ha già fatto, ciò che
    /// non si riconosce è dell'utente.
    async fn merged_among(self, unknown: Vec<RepositoryPath>) -> Vec<RepositoryPath> {
        let has_finished =
            self.failed.staged != self.before.staged || self.failed.head != self.before.head;
        if unknown.is_empty() || has_finished {
            return Vec::new();
        }
        let (git, layout) = (self.turn.git().reader(), self.turn.layout());
        let arriving = read_arriving(git, layout, self.arrivals).await;
        let arriving = arriving.unwrap_or_default();
        let merged = unknown.into_iter();
        merged
            .filter(|path| arriving.contains(path.as_str()))
            .collect()
    }

    /// Nel cestino, perché il loro contenuto non è altrove.
    async fn throw_away(self, files: &[RepositoryPath]) -> Result<(), OperationError> {
        let root = self.turn.layout().root();
        let files: Vec<_> = files.iter().map(|path| root.join(path.as_str())).collect();
        if files.is_empty() {
            return Ok(());
        }
        self.turn.trash().take(root, files).await
    }

    /// Commit da cui arrivano i file.
    fn versions(self) -> Vec<String> {
        self.arrivals.iter().filter_map(Arrival::commit).collect()
    }
}

/// Riporta alla versione in stage i file che contengono ciò che registra uno dei commit indicati, e quelli che
/// mancano. Restituisce gli altri, che restano come sono: può averli scritti l'utente.
pub async fn put_back_written(
    turn: &ChangeTurn,
    files: Vec<RepositoryPath>,
    versions: &[String],
) -> Result<Vec<RepositoryPath>, OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let files = files.into_iter();
    let (mut unknown, mut written): (Vec<_>, Vec<_>) =
        files.partition(|path| is_work_file(layout, path));
    // Al posto di un file che manca può esserci una cartella, con altri file dentro.
    written.retain(|path| find_obstructed(layout, [path]).is_none());
    for commit in versions {
        let known = written_from(git, layout, commit, unknown.clone()).await?;
        unknown.retain(|path| !known.contains(path));
        written.extend(known);
    }
    put_back(turn, written).await?;
    Ok(unknown)
}

async fn put_back(turn: &ChangeTurn, files: Vec<RepositoryPath>) -> Result<(), OperationError> {
    if let Ok(files) = ChosenFiles::try_from(files) {
        restore_from_stage(turn.git(), turn.layout(), &files).await?;
    }
    Ok(())
}

fn names_of(files: &[FileChange]) -> BTreeSet<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}
