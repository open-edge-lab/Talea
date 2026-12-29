//! Repository aperti dall'utente: solo su questi lavorano le altre operazioni.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_core::{ErrorCode, OperationError, Repository, RepositoryId, RepositoryLayout};
use tokio_util::sync::CancellationToken;

use crate::changes::{ExactCopies, KeptInTrash, ReturningWork, WaitingChanges};
use crate::history::History;
use crate::network::NetworkSlot;
use crate::repo_queue::RepositoryQueue;
use crate::undo::UndoJournal;
use crate::watch::WatchSlot;

#[derive(Debug)]
pub struct OpenRepository {
    repository: Repository,
    queue: RepositoryQueue,
    network: Arc<NetworkSlot>,
    history: Arc<History>,
    watch: WatchSlot,
    undo: UndoJournal,
    waiting: WaitingChanges,
    returning: ReturningWork,
    exact_copies: ExactCopies,
    kept_in_trash: KeptInTrash,
    /// Con cui fermare il commit in corso, se c'è.
    interruption: Mutex<Option<CancellationToken>>,
}

impl OpenRepository {
    pub fn queue(&self) -> &RepositoryQueue {
        &self.queue
    }

    /// Chi parla con un altro computer. Non occupa la coda.
    pub fn network(&self) -> &Arc<NetworkSlot> {
        &self.network
    }

    pub fn layout(&self) -> &RepositoryLayout {
        &self.repository.layout
    }

    pub fn history(&self) -> &Arc<History> {
        &self.history
    }

    pub fn watch(&self) -> &WatchSlot {
        &self.watch
    }

    pub fn undo(&self) -> &UndoJournal {
        &self.undo
    }

    pub fn waiting(&self) -> &WaitingChanges {
        &self.waiting
    }

    pub fn returning(&self) -> &ReturningWork {
        &self.returning
    }

    pub fn exact_copies(&self) -> &ExactCopies {
        &self.exact_copies
    }

    pub fn kept_in_trash(&self) -> &KeptInTrash {
        &self.kept_in_trash
    }

    pub fn interruption(&self) -> &Mutex<Option<CancellationToken>> {
        &self.interruption
    }
}

#[derive(Debug, Default)]
pub struct OpenRepositories(Mutex<Inner>);

#[derive(Debug, Default)]
struct Inner {
    by_id: HashMap<RepositoryId, Arc<OpenRepository>>,
    /// Le cartelle di lavoro collegate condividono branch e commit, quindi anche la coda e la rete.
    shared: HashMap<PathBuf, (RepositoryQueue, Arc<NetworkSlot>)>,
}

impl OpenRepositories {
    /// Riaprire un repository già aperto ne conserva la storia in memoria.
    pub fn add(&self, repository: Repository) {
        let mut inner = self.lock();
        let known = inner.by_id.get(&repository.id);
        if known.is_some_and(|known| known.repository == repository) {
            return;
        }
        let (queue, network) = inner
            .shared
            .entry(repository.layout.common_dir().to_owned())
            .or_default()
            .clone();
        let id = repository.id.clone();
        let opened = OpenRepository {
            repository,
            queue,
            network,
            history: Arc::default(),
            watch: WatchSlot::default(),
            undo: UndoJournal::default(),
            waiting: WaitingChanges::default(),
            returning: ReturningWork::default(),
            exact_copies: ExactCopies::default(),
            kept_in_trash: KeptInTrash::default(),
            interruption: Mutex::default(),
        };
        inner.by_id.insert(id, Arc::new(opened));
    }

    pub fn get(&self, id: &RepositoryId) -> Result<Arc<OpenRepository>, OperationError> {
        self.lock().by_id.get(id).cloned().ok_or_else(|| {
            OperationError::new(ErrorCode::RepositoryNotOpen, format!("{id} is not open"))
        })
    }

    /// Per un repository che non esiste più.
    pub fn forget(&self, id: &RepositoryId) {
        let mut inner = self.lock();
        if let Some(gone) = inner.by_id.remove(id) {
            inner.shared.remove(gone.layout().common_dir());
        }
    }

    /// Ferma chi parla con un altro computer: lo si fa prima di chiudere Talea.
    pub fn interrupt_networks(&self) {
        for (_, network) in self.lock().shared.values() {
            network.interrupt();
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Con il blocco attivo si toccano solo le due mappe, un passo alla volta: dopo un panico
        // altrove il loro contenuto resta valido.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use talea_core::{Repository, RepositoryLayout, Risk};

    use super::{OpenRepositories, OpenRepository};

    fn work_tree(name: &str, common_dir: &str) -> Repository {
        Repository::new(RepositoryLayout::WorkTree {
            work_tree: PathBuf::from(name),
            git_dir: PathBuf::from(name).join(".git"),
            common_dir: PathBuf::from(common_dir),
        })
        .unwrap()
    }

    #[tokio::test]
    async fn linked_work_trees_share_one_queue() {
        let repositories = OpenRepositories::default();
        let main = work_tree("/work/main", "/work/main/.git");
        let linked = work_tree("/work/linked", "/work/main/.git");
        let other = work_tree("/work/other", "/work/other/.git");
        for repository in [&main, &linked, &other] {
            repositories.add(repository.clone());
        }
        let [main, linked, other] =
            [&main, &linked, &other].map(|repository| repositories.get(&repository.id).unwrap());

        // Durante una modifica al repository principale, prova a leggere l'altro.
        let read_during_change = async |reader: &OpenRepository, patience: Duration| {
            let read = tokio::time::timeout(patience, reader.queue().run(Risk::Read, async {}));
            main.queue().run(Risk::LocalWrite, read).await
        };

        let linked = read_during_change(&linked, Duration::from_millis(50)).await;
        assert!(
            linked.is_err(),
            "a linked work tree must wait for the change"
        );
        let other = read_during_change(&other, Duration::from_secs(5)).await;
        assert!(other.is_ok(), "an unrelated repository must not wait");
    }
}
