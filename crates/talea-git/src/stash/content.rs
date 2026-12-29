//! Che cosa contiene uno stash, confrontato con ciò che è arrivato da quando è stato creato.

use std::collections::{BTreeMap, BTreeSet};

use talea_core::{CommitId, RepositoryLayout};

use crate::commit::read_commit;
use crate::comparison::{Comparison, compare};
use crate::error::GitError;
use crate::registered::{Registered, read_registered};
use crate::runner::Git;
use crate::touched::read_renames;
use crate::version_merge::{Versions, merge_versions};

/// Che cosa contiene uno stash, e che cosa è arrivato da allora.
#[derive(Debug)]
pub struct Content {
    pub stash: CommitId,
    /// Commit su cui torna.
    pub head: String,
    /// File che erano in stage, con una versione diversa da quella del commit di partenza.
    pub staged: BTreeSet<String>,
    /// File che nella cartella erano diversi da com'erano in stage.
    changed: BTreeSet<String>,
    /// File allora nuovi.
    pub new: BTreeMap<String, Registered>,
    /// File cambiati fra il commit di partenza e l'ultimo.
    arrived: BTreeSet<String>,
}

/// File di cui in stage c'era una versione diversa da quella sul disco, con quella che ci può tornare. Se manca, il
/// file era in stage come eliminato.
#[derive(Default)]
pub struct TwoVersions {
    pub fitting: BTreeMap<String, Option<Registered>>,
    /// Quelli in cui si scontra con ciò che è arrivato.
    pub clashing: BTreeSet<String>,
}

impl TwoVersions {
    pub fn are_whole(&self) -> bool {
        self.clashing.is_empty()
    }
}

impl Content {
    /// `head` è il commit su cui torna.
    pub async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        stash: CommitId,
        head: &str,
    ) -> Result<Self, GitError> {
        let [base, stage, new] = [1, 2, 3].map(|parent| format!("{stash}^{parent}"));
        let new = async {
            let has_new = read_commit(git, repository, stash).await?.parents.len() > 2;
            if has_new {
                read_registered(git, repository, &new, &[]).await
            } else {
                Ok(BTreeMap::new())
            }
        };
        let work = stash.to_string();
        let (staged, changed, arrived, new) = tokio::try_join!(
            compare(git, repository, &base, &stage),
            compare(git, repository, &stage, &work),
            compare(git, repository, &base, head),
            new,
        )?;
        Ok(Self {
            stash,
            head: head.to_owned(),
            staged: all_names(staged),
            changed: all_names(changed),
            arrived: all_names(arrived),
            new,
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        let tracked = self.staged.union(&self.changed);
        tracked.chain(self.new.keys())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.staged.contains(name) || self.has_newer(name)
    }

    /// Vero se nella cartella c'era una versione diversa da quella in stage.
    fn has_newer(&self, name: &str) -> bool {
        self.changed.contains(name) || self.new.contains_key(name)
    }

    /// Vero se dove stava il file è arrivata una cartella, o un file al posto di una delle sue.
    fn is_place_taken(&self, name: &str) -> bool {
        let is_inside = |one: &str, other: &str| {
            let rest = one.strip_prefix(other);
            rest.is_some_and(|rest| rest.starts_with('/'))
        };
        let mut arrived = self.arrived.iter();
        arrived.any(|other| is_inside(other, name) || is_inside(name, other))
    }

    /// Le versioni che erano in stage, unite a ciò che è arrivato. Git lo fa solo se nella cartella non ci sono
    /// conflitti.
    pub async fn merge_two_versions(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
    ) -> Result<TwoVersions, GitError> {
        let names = self.staged.iter().filter(|name| self.has_newer(name));
        let names: Vec<_> = names.map(String::as_str).collect();
        let mut found = TwoVersions::default();
        if names.is_empty() {
            return Ok(found);
        }
        let [base, stage] = [1, 2].map(|parent| format!("{}^{parent}", self.stash));
        // Se in stage un file aveva cambiato nome, ciò che è arrivato riguarda quello di prima.
        let renames = read_renames(git, repository, &base, &stage).await?;
        let origins: BTreeMap<_, _> = renames.into_iter().map(|(old, new)| (new, old)).collect();
        let origin_of = |name: &str| {
            origins
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.to_owned())
        };
        let earlier: Vec<_> = names.iter().map(|name| origin_of(name)).collect();
        let earlier: Vec<_> = earlier.iter().map(String::as_str).collect();
        let (base, mut stage, arrived) = tokio::try_join!(
            read_registered(git, repository, &base, &earlier),
            read_registered(git, repository, &stage, &names),
            read_registered(git, repository, &self.head, &earlier),
        )?;
        for (name, origin) in names.into_iter().zip(earlier) {
            let ready = stage.remove(name);
            let has_arrived = self.arrived.contains(name);
            // Ne è arrivato un altro con il nome nuovo, o una cartella: rimettendo il mio, il suo sembrerebbe
            // eliminato.
            let is_taken = self.is_place_taken(name) || has_arrived && name != origin;
            let fitting = if is_taken {
                None
            } else if !has_arrived && !self.arrived.contains(origin) {
                Some(ready)
            } else if let (Some(base), Some(ours), Some(theirs)) =
                (base.get(origin), arrived.get(origin), &ready)
            {
                let versions = Versions { base, ours, theirs };
                merge_versions(git, repository, versions).await?.map(Some)
            } else {
                None
            };
            match fitting {
                Some(ready) => {
                    found.fitting.insert(name.to_owned(), ready);
                }
                None => {
                    found.clashing.insert(name.to_owned());
                }
            }
        }
        Ok(found)
    }
}

fn all_names(mut comparison: Comparison) -> BTreeSet<String> {
    let submodules = std::mem::take(&mut comparison.submodules);
    let mut names = comparison.into_names();
    names.extend(submodules);
    names
}
