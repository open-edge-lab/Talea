//! Avvisi quando un repository cambia sul disco: un commit fatto da terminale, un file salvato.
//!
//! Si osserva solo mentre qualcuno guarda, e chi guarda lo stesso repository condivide
//! l'osservazione.

mod classify;
mod pace;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use notify::{Config, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};
use schemars::JsonSchema;
use serde::Serialize;
use talea_core::{ErrorCode, OperationError, RepositoryLayout};
use tokio::sync::watch;
use tokio::time::Instant;

use self::classify::GitFolders;
use self::pace::Pace;

/// Ciò che può essere cambiato dall'ultimo avviso.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RepositoryChange {
    /// Branch, tag, stash, worktree o commit corrente.
    pub references: bool,
    /// File di lavoro o area di stage.
    pub files: bool,
}

impl RepositoryChange {
    const EVERYTHING: Self = Self {
        references: true,
        files: true,
    };

    fn is_empty(self) -> bool {
        self == Self::default()
    }

    fn or(self, other: Self) -> Self {
        Self {
            references: self.references || other.references,
            files: self.files || other.files,
        }
    }
}

/// Quante volte è cambiata ogni parte. Un conteggio non va mai perso, anche se chi guarda è lento.
#[derive(Debug, Clone, Copy, Default)]
struct Counts {
    references: u64,
    files: u64,
}

impl Counts {
    fn add(&mut self, change: RepositoryChange) {
        self.references += u64::from(change.references);
        self.files += u64::from(change.files);
    }

    fn since(self, seen: Self) -> RepositoryChange {
        RepositoryChange {
            references: self.references != seen.references,
            files: self.files != seen.files,
        }
    }
}

/// Osservazione di un repository, condivisa da chi lo guarda. Finisce con l'ultimo di loro.
#[derive(Debug)]
struct SharedWatcher {
    counts: watch::Receiver<Counts>,
    _watcher: RecommendedWatcher,
}

/// Osservazione in corso di un repository aperto, se qualcuno lo sta guardando.
#[derive(Debug, Default)]
pub struct WatchSlot(tokio::sync::Mutex<Weak<SharedWatcher>>);

impl WatchSlot {
    pub async fn watch(
        &self,
        layout: &RepositoryLayout,
    ) -> Result<RepositoryWatch, OperationError> {
        let mut slot = self.0.lock().await;
        let shared = if let Some(shared) = slot.upgrade() {
            shared
        } else {
            let layout = layout.clone();
            // Una cartella di rete può rispondere lentamente: fuori dai thread asincroni.
            let started = tokio::task::spawn_blocking(move || start(&layout)).await;
            let started = started.map_err(|error| not_watchable(&error))?;
            let shared = Arc::new(started.map_err(|error| not_watchable(&error))?);
            *slot = Arc::downgrade(&shared);
            shared
        };
        Ok(RepositoryWatch::new(shared))
    }
}

fn start(layout: &RepositoryLayout) -> notify::Result<SharedWatcher> {
    let folders = GitFolders::of(layout);
    let (counter, counts) = watch::channel(Counts::default());
    let report = move |event: notify::Result<notify::Event>| {
        let change = match event {
            // Il sistema ha perso degli avvisi, oppure non sa dire quali: può essere cambiato tutto.
            Ok(event) if event.need_rescan() => RepositoryChange::EVERYTHING,
            Ok(event) => event
                .paths
                .iter()
                .map(|path| folders.classify(path))
                .fold(RepositoryChange::default(), RepositoryChange::or),
            Err(error) => {
                tracing::debug!(%error, "file watching reported an error");
                RepositoryChange::EVERYTHING
            }
        };
        if !change.is_empty() {
            counter.send_modify(|counts| counts.add(change));
        }
    };
    let config = Config::default()
        // Senza le aperture dei file: altrimenti ogni lettura di git sembrerebbe una modifica.
        .with_event_kinds(EventKindMask::CORE)
        // Un collegamento fra i dati di git farebbe osservare qualsiasi altra parte del disco.
        .with_follow_symlinks(false);
    let mut watcher = RecommendedWatcher::new(report, config)?;
    for (folder, mode) in watched_folders(layout) {
        watcher.watch(&folder, mode)?;
    }
    Ok(SharedWatcher {
        counts,
        _watcher: watcher,
    })
}

/// Cartelle da osservare, senza ripetere quelle già comprese in un'altra.
fn watched_folders(layout: &RepositoryLayout) -> Vec<(PathBuf, RecursiveMode)> {
    let git_folders = match layout {
        RepositoryLayout::Bare { git_dir } => vec![git_dir],
        RepositoryLayout::WorkTree {
            git_dir,
            common_dir,
            ..
        } => vec![common_dir, git_dir],
    };
    // Su Linux ogni sottocartella costa: si osservano solo i dati di git, senza gli oggetti. I
    // file di lavoro si rileggono quando si torna alla finestra.
    if cfg!(target_os = "linux") {
        let inside = |folder: &Path| {
            ["refs", "worktrees", "logs/refs"]
                .map(|name| (folder.join(name), RecursiveMode::Recursive))
        };
        return git_folders
            .into_iter()
            .flat_map(|folder| {
                let own = [(folder.clone(), RecursiveMode::NonRecursive)];
                own.into_iter().chain(inside(folder))
            })
            .filter(|(folder, _)| is_real_folder(folder))
            .collect();
    }
    let mut folders: Vec<PathBuf> = Vec::new();
    let all = layout
        .work_tree()
        .into_iter()
        .chain(git_folders.into_iter().map(PathBuf::as_path));
    for folder in all {
        if !folders.iter().any(|watched| folder.starts_with(watched)) {
            folders.push(folder.to_owned());
        }
    }
    folders
        .into_iter()
        .map(|folder| (folder, RecursiveMode::Recursive))
        .collect()
}

/// Falso anche per un collegamento a una cartella.
fn is_real_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|kind| kind.is_dir())
}

fn not_watchable(error: &dyn std::error::Error) -> OperationError {
    OperationError::new(ErrorCode::RepositoryNotWatchable, error.to_string())
}

/// Un repository visto da un'interfaccia.
#[derive(Debug)]
pub struct RepositoryWatch {
    counts: watch::Receiver<Counts>,
    /// Ciò che è già stato comunicato.
    seen: Counts,
    pace: Pace,
    _shared: Arc<SharedWatcher>,
}

impl RepositoryWatch {
    fn new(shared: Arc<SharedWatcher>) -> Self {
        let mut counts = shared.counts.clone();
        let seen = *counts.borrow_and_update();
        Self {
            counts,
            seen,
            pace: Pace::default(),
            _shared: shared,
        }
    }

    /// Attende la prossima novità. Le modifiche ravvicinate formano un solo avviso.
    ///
    /// Restituisce `None` se l'osservazione è finita. Abbandonare l'attesa non perde nulla.
    pub async fn changed(&mut self) -> Option<RepositoryChange> {
        loop {
            let counts = *self.counts.borrow_and_update();
            let change = counts.since(self.seen);
            if change.is_empty() {
                self.counts.changed().await.ok()?;
                continue;
            }
            let due = self.pace.due(change, Instant::now());
            tokio::select! {
                () = tokio::time::sleep_until(due) => {
                    self.seen = counts;
                    self.pace.reported(Instant::now());
                    return Some(change);
                }
                // Può essere arrivato qualcosa di più urgente: si ricalcola quando avvisare.
                changed = self.counts.changed() => changed.ok()?,
            }
        }
    }
}

#[cfg(test)]
mod tests;
