//! Contenuti che si ritrovano altrove: in un commit, o in ciò che lo stage conteneva in un altro momento.

use std::collections::{BTreeSet, HashMap, HashSet};

use talea_core::{RepositoryLayout, RepositoryPath};

use crate::authorship::read_contents;
use crate::chosen_versions::ChosenVersions;
use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::registered::read_registered;
use crate::runner::{ChangingGit, Git};
use crate::staged_file::{SETTLED, StagedFiles, read_entries};
use crate::work_file::is_work_file;

/// Conta solo il contenuto: il nome può essere un altro.
#[derive(Debug, Default)]
pub struct KnownContents(HashSet<ObjectId>);

impl KnownContents {
    /// Ciò che questi commit registrano per questi nomi. Uno che non esiste non registra nulla.
    pub async fn registered(
        git: &Git,
        repository: &RepositoryLayout,
        commits: &[String],
        names: &[&str],
    ) -> Self {
        let mut known = HashSet::new();
        for commit in commits {
            let registered = read_registered(git, repository, commit, names).await;
            let registered = registered.unwrap_or_default().into_values();
            known.extend(registered.map(|registered| registered.object));
        }
        Self(known)
    }

    /// Anche ciò che lo stage conteneva, versioni di un conflitto comprese.
    #[must_use]
    pub fn and_staged(mut self, stage: &StagedFiles) -> Self {
        self.0.extend(stage.objects());
        self
    }

    /// Anche ciò che è venuto fuori scegliendo una versione: si rifà in un attimo.
    #[must_use]
    pub fn and_chosen(mut self, repository: &RepositoryLayout) -> Self {
        self.0.extend(ChosenVersions::read(repository).chosen());
        self
    }

    /// Anche le versioni fra cui scegliere, dei file indicati che sono in conflitto o che lo erano. Il nome con cui le
    /// registra un commit può essere un altro.
    pub async fn and_in_conflict(
        mut self,
        git: &Git,
        repository: &RepositoryLayout,
        names: &[&str],
    ) -> Result<Self, GitError> {
        for list in ["--unmerged", "--resolve-undo"] {
            let entries = read_entries(git, repository, list, names).await?;
            let wanted = names.iter().filter_map(|name| entries.get(*name));
            self.0.extend(wanted.flatten().map(|entry| entry.object));
        }
        Ok(self)
    }

    /// Fra i file indicati, quelli che nella cartella e in stage contengono solo questo. Uno che manca non contiene
    /// nulla.
    pub async fn among(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        files: &[RepositoryPath],
    ) -> Result<BTreeSet<RepositoryPath>, GitError> {
        if files.is_empty() {
            return Ok(BTreeSet::new());
        }
        let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
        let staged = read_entries(git.reader(), repository, "--stage", &names).await?;
        let is_staged_known = |path: &RepositoryPath| {
            let entries = staged.get(path.as_str()).into_iter().flatten();
            // Di un conflitto aperto lo stage contiene solo le versioni di partenza.
            let mut settled = entries.filter(|entry| entry.version == SETTLED);
            settled.all(|entry| self.0.contains(&entry.object))
        };
        let present = files.iter().filter(|path| is_work_file(repository, path));
        // Mancano quelli che non si lasciano leggere: di loro non si sa.
        let contents = read_contents(git, repository, present.cloned().collect()).await?;
        let contents: HashMap<_, _> = contents.into_iter().collect();
        let is_known = |path: &RepositoryPath| match contents.get(path) {
            Some(content) => self.0.contains(content),
            None => !is_work_file(repository, path),
        };
        let same = files
            .iter()
            .filter(|path| is_known(path) && is_staged_known(path));
        Ok(same.cloned().collect())
    }
}
