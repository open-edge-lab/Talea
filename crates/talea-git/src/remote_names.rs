//! Come si chiamano davvero i branch di ogni remoto, e quali qui non si possono ricordare.
//!
//! Per git un branch di un remoto è un file con il suo nome. Su Windows e macOS `Main` e `main` sono lo stesso file, e
//! una cartella resta scritta come la prima volta: `release/1.0` si può vedere come `Release/1.0`. Chiunque possa
//! creare un branch potrebbe così far passare i suoi commit per quelli di un altro. Perciò il nome che si vede e che si
//! segue è quello che dice il remoto, e quando non si sa di chi sia un posto non si scarica nessuno.

mod deciding;
mod learned;
mod storing;
mod writable;

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use talea_core::{
    AnyBranch, LeftOutName, ReferenceName, RemoteBranch, RepositoryLayout, WhyLeftOut,
};

pub(crate) use self::deciding::Evidence;
pub(crate) use self::learned::Learned;
pub(crate) use self::writable::can_be_a_file;
use crate::error::GitError;
use crate::known_references::{KnownReferences, REMOTES};
use crate::named_references::NamedReference;
use crate::runner::Git;
use crate::work_file::IS_CASE_IGNORED;

/// Ciò che si sa dei branch di ogni remoto. Resta su disco: anche senza rete si segue il branch giusto.
#[derive(Debug, Default)]
pub struct RemoteNames(OnceLock<Mutex<BTreeMap<String, Learned>>>);

impl RemoteNames {
    /// Dà a ogni branch il nome che ha nel remoto. Quelli contesi non si mostrano: non si sa di chi siano.
    pub fn spell(&self, repository: &RepositoryLayout, branches: &mut Vec<RemoteBranch>) {
        if !IS_CASE_IGNORED {
            return;
        }
        let known = self.open(repository);
        for (remote, learned) in known.iter() {
            let own = branches.iter().filter(|branch| branch.remote == *remote);
            let names: Vec<_> = own.map(|branch| branch.name.as_str()).collect();
            let mut spelled = learned.spell(&names).into_iter();
            branches.retain_mut(|branch| {
                if branch.remote != *remote {
                    return true;
                }
                let name = spelled.next().flatten();
                let is_shown = name.is_some();
                branch.name = name.unwrap_or_default();
                is_shown
            });
        }
    }

    /// Un branch, se l'utente lo vede con questo nome. Quello di un remoto non c'è, se nel suo posto se ne vede un
    /// altro che per il disco è lo stesso file: chiedendolo a git si otterrebbe quello.
    pub async fn find(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        branch: &AnyBranch,
    ) -> Result<NamedReference, GitError> {
        match branch {
            AnyBranch::Local { .. } => {
                NamedReference::read(git, repository, branch.full_name()).await
            }
            AnyBranch::Remote { remote, name } => {
                self.find_in(git, repository, remote.as_str(), name).await
            }
        }
    }

    /// Come [`Self::find`], per un branch di un remoto.
    pub async fn find_in(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
        remote: &str,
        name: &ReferenceName,
    ) -> Result<NamedReference, GitError> {
        let folder = format!("{REMOTES}{remote}");
        let full = format!("{folder}/{name}");
        if !IS_CASE_IGNORED {
            return NamedReference::read(git, repository, full).await;
        }
        let listed = KnownReferences::read(git, repository, &[&folder]).await?;
        let (names, objects): (Vec<_>, Vec<_>) = listed.branches_of(remote).unzip();
        let spelled = self.of(repository, remote).unwrap_or_default();
        let mut shown = spelled.spell(&names).into_iter().zip(objects);
        let found = shown.find(|(shown, _)| shown.as_deref() == Some(name.as_str()));
        Ok(match found {
            Some((_, object)) => NamedReference::to(full, object),
            None => NamedReference::missing(full),
        })
    }

    /// Un branch che l'utente ha appena creato nel remoto: quel nome lo ha scelto lui.
    pub fn own(&self, repository: &RepositoryLayout, remote: &str, name: &str) {
        self.change(repository, remote, |learned| learned.own(name));
    }

    /// Un remoto ha cambiato nome, e i suoi branch sono gli stessi.
    pub fn rename(&self, repository: &RepositoryLayout, from: &str, to: &str) {
        let known = self.of(repository, from).unwrap_or_default();
        self.change(repository, to, |learned| *learned = known);
        self.forget(repository, from);
    }

    /// Un remoto nuovo può avere il nome di uno di prima: con i suoi branch non c'entra.
    pub fn forget(&self, repository: &RepositoryLayout, remote: &str) {
        self.change(repository, remote, |learned| *learned = Learned::default());
    }

    /// Ciò che non si scarica, da dire all'utente.
    pub fn left_out(&self, repository: &RepositoryLayout) -> Vec<LeftOutName> {
        let known = self.open(repository);
        let mut found = Vec::new();
        for (remote, learned) in known.iter() {
            let name = |(name, why): (&String, &WhyLeftOut), is_tag| LeftOutName {
                remote: remote.clone(),
                name: name.clone(),
                is_tag,
                why: why.clone(),
            };
            found.extend(learned.left_out().iter().map(|it| name(it, false)));
            found.extend(learned.left_out_tags().iter().map(|it| name(it, true)));
        }
        found
    }

    /// Niente se di quel remoto non si sa ancora nulla.
    pub(crate) fn of(&self, repository: &RepositoryLayout, remote: &str) -> Option<Learned> {
        self.open(repository).get(remote).cloned()
    }

    pub(crate) fn change(
        &self,
        repository: &RepositoryLayout,
        remote: &str,
        change: impl FnOnce(&mut Learned),
    ) {
        if !IS_CASE_IGNORED {
            return;
        }
        let mut known = self.open(repository);
        let before = known.get(remote).cloned();
        let mut learned = before.clone().unwrap_or_default();
        change(&mut learned);
        if learned == before.unwrap_or_default() {
            return;
        }
        known.insert(remote.to_owned(), learned);
        if let Err(error) = storing::write(repository, &known) {
            // Finché Talea resta aperta si ricorda lo stesso. Poi lo chiederà di nuovo al remoto.
            tracing::warn!(%error, "the names of the remote branches were not saved");
        }
    }

    fn open(&self, repository: &RepositoryLayout) -> MutexGuard<'_, BTreeMap<String, Learned>> {
        let known = self.0.get_or_init(|| {
            let known = if IS_CASE_IGNORED {
                storing::read(repository)
            } else {
                BTreeMap::new()
            };
            Mutex::new(known)
        });
        // Ogni voce si sostituisce tutta insieme.
        known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
