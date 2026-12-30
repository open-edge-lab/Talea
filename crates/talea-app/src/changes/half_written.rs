//! File che un comando ha scritto prima di fermarsi. Vanno rimessi com'erano senza toccare ciò che nello stesso
//! momento ha scritto l'utente: un hook può lavorare per minuti, e intanto nell'editor si continua.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{ChosenFiles, FileChange, Head, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Arrival, Stamps, checked_out_from, find_obstructed, find_overwritten, is_work_file,
    known_contents, moved_from, read_difference, read_status, read_touched_by, remove_files,
    restore_from_stage, written_exactly_from, written_from,
};

use super::ChangeTurn;
use super::local_work::parse_all;
use super::unregistered::find_unregistered;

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
    /// Dove si è tornati. Di solito dov'era prima, o al commit che intanto ha creato qualcun altro.
    pub home: &'a Head,
    pub stage: LeftStage,
    pub arrivals: &'a [Arrival],
    /// Risultato dell'ultima unione di due versioni, se git se lo ricorda e se è proprio la sua.
    pub merged: Option<&'a str>,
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
        // Ciò che era già modificato il comando non lo ha toccato: si sarebbe rifiutato di cominciare. A meno che
        // intanto qualcuno non lo abbia registrato.
        let registered = self.registered_meanwhile().await?;
        let mut known = names_of(&self.before.unstaged);
        known.retain(|name| !registered.contains(*name));
        let changed = &names_of(&now.unstaged) - &known;
        let mut new = &new_in(&now) - &new_in(self.before);
        // Uno ignorato lo stato non lo elenca.
        let hidden = find_overwritten(git.reader(), layout, self.arrivals).await?;
        new.extend(hidden.iter().map(String::as_str));
        let files = parse_all(changed.union(&new).copied())?;
        let seen = Stamps::of(layout, &files);
        let touched = read_touched_by(git.reader(), layout, self.arrivals).await;
        let mut written = self.written_among(files, &new, touched.as_ref()).await?;
        // Una cartella che l'altro branch ha rinominato si porta dietro anche i file che c'erano solo in questo.
        let mut elsewhere = parse_all(new.iter().copied())?;
        elsewhere.retain(|path| !written.contains(path));
        let moved = match self.home.commit() {
            Some(home) => moved_from(git, layout, &home.to_string(), elsewhere).await?,
            None => BTreeMap::new(),
        };
        written.extend(moved.keys().cloned());
        written.retain(|path| seen.is_current(layout, path));
        let (brought, rewritten): (Vec<_>, Vec<_>) = written
            .into_iter()
            .partition(|path| new.contains(path.as_str()));
        remove_files(layout, &brought, &seen)?;
        // Git toglie un file prima di riscriverlo. Gli altri che mancano li ha eliminati l'utente.
        let touched = touched.unwrap_or_default();
        let missing = parse_all(changed)?.into_iter();
        let is_own = |path: &RepositoryPath| {
            touched.contains(path.as_str()) || moved.values().any(|origin| origin == path)
        };
        let missing = missing.filter(|path| is_own(path) && !is_work_file(layout, path));
        put_back(self.turn, rewritten.into_iter().chain(missing)).await
    }

    /// File cambiati dai commit che qualcun altro ha creato mentre il comando lavorava.
    async fn registered_meanwhile(self) -> Result<BTreeSet<String>, OperationError> {
        let commits = self.before.head.commit().zip(self.home.commit());
        match commits.filter(|(before, home)| before != home) {
            Some((before, home)) => {
                let (git, layout) = (self.turn.git().reader(), self.turn.layout());
                Ok(read_difference(git, layout, before, home).await?)
            }
            None => Ok(BTreeSet::new()),
        }
    }

    /// Fra i file che prima non erano così, quelli che ha scritto il comando. `touched` sono i nomi che può aver
    /// cambiato: se non si sanno, conta solo ciò che si ritrova in un commit.
    async fn written_among(
        self,
        files: Vec<RepositoryPath>,
        new: &BTreeSet<&str>,
        touched: Option<&BTreeSet<String>>,
    ) -> Result<Vec<RepositoryPath>, OperationError> {
        let (git, layout) = (self.turn.git(), self.turn.layout());
        let is_touched =
            |path: &RepositoryPath| touched.is_none_or(|touched| touched.contains(path.as_str()));
        let (named, others): (Vec<_>, Vec<_>) = files.into_iter().partition(is_touched);
        let versions = self.versions();
        let (mut written, mut unknown) = recognise(self.turn, named, &versions).await?;
        // Può averli portati in una cartella rinominata: quel nome non è in nessun commit.
        let mut elsewhere: Vec<_> = unknown.iter().cloned().chain(others).collect();
        elsewhere.retain(|path| new.contains(path.as_str()));
        for commit in &versions {
            let moved = moved_from(git, layout, commit, elsewhere.clone()).await?;
            elsewhere.retain(|path| !moved.contains_key(path));
            unknown.retain(|path| !moved.contains_key(path));
            written.extend(moved.into_keys());
        }
        if touched.is_none() || self.is_result_known() {
            // Ogni versione che il comando può aver scritto è già stata riconosciuta: questi sono dell'utente.
            return Ok(written);
        }
        // Restano quelli in cui può aver unito due versioni.
        unknown.retain(|path| self.is_as_left(path));
        if let Some(merged) = self.merged {
            written.extend(written_from(git, layout, merged, unknown).await?);
            return Ok(written);
        }
        unknown.retain(|path| !is_named_in(&self.failed.conflicted, path, |file| &file.path));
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

    /// Falso se, appena il comando si è fermato, il file era già diverso da quello che ha messo in stage: lo ha
    /// cambiato qualcun altro. Se lo stage non lo ha toccato non si può sapere.
    fn is_as_left(self, path: &RepositoryPath) -> bool {
        self.stage == LeftStage::Untouched
            || !is_named_in(&self.failed.unstaged, path, |file| &file.path)
                && !is_named_in(&self.failed.untracked, path, |name| name)
    }

    /// Vero se i commit in arrivo dicono già com'è ogni file: il comando non deve unire versioni diverse.
    fn is_result_known(self) -> bool {
        self.arrivals.iter().all(|arrival| {
            matches!(
                arrival,
                Arrival::Whole { .. } | Arrival::Merged { .. } | Arrival::Files { .. }
            )
        })
    }

    /// Commit e cartelle con ciò che può aver scritto il comando. Se ha già creato dei commit, i suoi file possono
    /// essere come in quello a cui è arrivato.
    fn versions(self) -> Vec<String> {
        let arrived = self.arrivals.iter().filter_map(Arrival::commit);
        let reached = [&self.failed.head].into_iter();
        let reached = reached.filter(|head| **head != self.before.head);
        let reached = reached.filter_map(Head::commit);
        let reached = reached.map(|commit| commit.to_string());
        arrived.chain(reached).collect()
    }
}

fn is_named_in<T>(files: &[T], path: &RepositoryPath, name: impl Fn(&T) -> &String) -> bool {
    files.iter().any(|file| name(file) == path.as_str())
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
    let written = find_written(turn, present, versions).await?;
    put_back(turn, written.into_iter().chain(missing)).await
}

/// Fra i file indicati, quelli che ha scritto git partendo da uno dei commit indicati.
pub async fn find_written(
    turn: &ChangeTurn,
    files: Vec<RepositoryPath>,
    versions: &[String],
) -> Result<Vec<RepositoryPath>, OperationError> {
    let (written, _) = recognise(turn, files, versions).await?;
    Ok(written)
}

/// Divide i file fra quelli che ha scritto git partendo da uno dei commit indicati, e gli altri. Mancano quelli che del
/// commit contengono tutto e in più qualcosa che non si registra, come dei risultati appena calcolati: sono
/// dell'utente.
async fn recognise(
    turn: &ChangeTurn,
    files: Vec<RepositoryPath>,
    versions: &[String],
) -> Result<(Vec<RepositoryPath>, Vec<RepositoryPath>), OperationError> {
    let (git, layout) = (turn.git(), turn.layout());
    let (mut written, mut unknown) = (Vec::new(), files);
    let mut own = BTreeSet::new();
    for commit in versions {
        let mut known = checked_out_from(git, layout, commit, unknown.clone()).await?;
        if let Ok(files) = ChosenFiles::try_from(known.iter().cloned().collect::<Vec<_>>()) {
            // Se è identico anche a ciò che git scrive è suo: un collega può averlo registrato con i risultati.
            let mut more = find_unregistered(turn, &files).await?;
            let exact = written_exactly_from(git.reader(), layout, commit, more.clone()).await?;
            more.retain(|path| !exact.contains(path));
            known.retain(|path| !more.contains(path));
            own.extend(more);
        }
        unknown.retain(|path| !known.contains(path));
        written.extend(known);
    }
    unknown.retain(|path| !own.contains(path));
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
