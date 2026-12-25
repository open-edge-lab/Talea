//! Repository aperti dall'utente: solo su questi lavorano le altre operazioni.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_core::{ErrorCode, OperationError, Repository, RepositoryId, RepositoryLayout};

use crate::repo_queue::RepositoryQueue;

#[derive(Debug)]
pub struct OpenRepository {
    repository: Repository,
    queue: RepositoryQueue,
}

impl OpenRepository {
    pub fn queue(&self) -> &RepositoryQueue {
        &self.queue
    }

    pub fn layout(&self) -> &RepositoryLayout {
        &self.repository.layout
    }

    pub fn work_tree(&self) -> Result<&Path, OperationError> {
        match &self.repository.layout {
            RepositoryLayout::WorkTree { work_tree, .. } => Ok(work_tree),
            RepositoryLayout::Bare { git_dir } => Err(OperationError::new(
                ErrorCode::RepositoryWithoutWorkTree,
                format!("{} is a bare repository", git_dir.display()),
            )),
        }
    }
}

#[derive(Debug, Default)]
pub struct OpenRepositories(Mutex<Inner>);

#[derive(Debug, Default)]
struct Inner {
    by_id: HashMap<RepositoryId, Arc<OpenRepository>>,
    /// Le cartelle di lavoro collegate condividono branch e commit, quindi anche la coda.
    queues: HashMap<PathBuf, RepositoryQueue>,
}

impl OpenRepositories {
    pub fn add(&self, repository: Repository) {
        let mut inner = self.lock();
        let queue = inner
            .queues
            .entry(repository.layout.common_dir().to_owned())
            .or_default()
            .clone();
        inner.by_id.insert(
            repository.id.clone(),
            Arc::new(OpenRepository { repository, queue }),
        );
    }

    pub fn get(&self, id: &RepositoryId) -> Result<Arc<OpenRepository>, OperationError> {
        self.lock().by_id.get(id).cloned().ok_or_else(|| {
            OperationError::new(ErrorCode::RepositoryNotOpen, format!("{id} is not open"))
        })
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

    use talea_core::{ErrorCode, Repository, RepositoryLayout, Risk};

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

    #[test]
    fn bare_repositories_have_no_work_tree() {
        let repositories = OpenRepositories::default();
        let bare = Repository::new(RepositoryLayout::Bare {
            git_dir: PathBuf::from("/a.git"),
        })
        .unwrap();
        repositories.add(bare.clone());

        let error = repositories.get(&bare.id).unwrap().work_tree().unwrap_err();

        assert_eq!(error.code, ErrorCode::RepositoryWithoutWorkTree);
    }
}
